//! Consultation explicite des verrouillages récents d’un seul utilisateur.
//! Le pont ne fournit ni serveur, ni SID, ni filtre de journal.
use super::{active, browse, changes, json, permitted, Data, Directory, Duration, Instant, Result, Value};
pub(super) mod health;
#[cfg(test)]
pub(super) use super::banc::controleurs::{self as journal, locate, pdc};

const INVALID: &str = "Relisez la fiche utilisateur avant de consulter les verrouillages.";
const UNREADABLE: &str = "Événement de verrouillage incomplet ou inattendu. Lecture interrompue.";
pub(super) const TIMEOUT: &str = "Délai de consultation du contrôleur dépassé. Résultat indéterminé.";
const LIMIT: usize = 20;
/// Échecs Kerberos comptés dans ce délai avant un verrouillage, en secondes.
const BEFORE: i64 = 300;

#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    Events(u64),
    Logons,
}

fn prepare(v: &Value) -> Result<(browse::Request, &str, Lookup)> {
    let lookup = match (
        v.as_object().map(|o| o.len()),
        v.get("days"),
        v.get("logons"),
    ) {
        (Some(4), None, None) => Lookup::Events(1),
        (Some(5), Some(d), None) => Lookup::Events(
            d.as_u64()
                .filter(|days| matches!(days, 1 | 3 | 7 | 30))
                .ok_or(INVALID)?,
        ),
        (Some(5), None, Some(Value::Bool(true))) => Lookup::Logons,
        _ => return Err(INVALID.into()),
    };
    if v["action"] != "DirectoryLockouts" {
        return Err(INVALID.into());
    }
    let account = v["account"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
        .ok_or(INVALID)?;
    let request = browse::Request::parse(&json!({
        "action":"DirectoryBrowse","op":"detail","kind":"user","id":v["id"],"dn":v["dn"]
    }))?;
    Ok((request, account, lookup))
}

fn hostname(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

pub(super) fn controller(name: &str, domain: &str) -> bool {
    hostname(name)
        && name
            .split_once('.')
            .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case(domain))
}

// SID de domaine S-1-5-21-D1-D2-D3-RID. L’autorité est en grand-boutiste,
// les cinq sous-autorités en petit-boutiste. Aucune chaîne de la vue n’entre
// dans la requête XPath.
pub(super) fn sid_text(bytes: &[u8]) -> Result<String> {
    let bad = "Identifiant de sécurité absent ou incompatible avec un compte du domaine.";
    if bytes.len() != 28 || bytes[..12] != [1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0] {
        return Err(bad.into());
    }
    let n = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    if n(24) == 0 {
        return Err(bad.into());
    }
    Ok(format!("S-1-5-21-{}-{}-{}-{}", n(12), n(16), n(20), n(24)))
}

fn filter(sid: &[u8], days: u64) -> Result<String> {
    event_filter(sid, days, false)
}
fn event_filter(sid: &[u8], days: u64, failures: bool) -> Result<String> {
    let id = if failures { 4771 } else { 4740 };
    let sid = sid_text(sid)?;
    if !matches!(days, 1 | 3 | 7 | 30) {
        return Err(INVALID.into());
    }
    let age = days * 86_400_000;
    Ok(format!("*[System[Provider[@Name='Microsoft-Windows-Security-Auditing'] and EventID={id} and TimeCreated[timediff(@SystemTime) >= 0 and timediff(@SystemTime) <= {age}]] and EventData[Data[@Name='TargetSid']='{sid}']]"))
}

// Windows choisit un seul émulateur PDC dans le domaine actif. Ni le
// formulaire ni la configuration portable ne peuvent fournir son adresse.
#[cfg(all(windows, not(test)))]
pub(super) fn pdc(domain: &str) -> Option<String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::NetworkManagement::NetManagement::NetApiBufferFree;
    use windows::Win32::Networking::ActiveDirectory::*;
    let mut info = std::ptr::null_mut();
    unsafe {
        let code = DsGetDcNameW(
            PCWSTR::null(),
            &HSTRING::from(domain),
            None,
            PCWSTR::null(),
            DS_DIRECTORY_SERVICE_REQUIRED | DS_IS_DNS_NAME | DS_PDC_REQUIRED | DS_RETURN_DNS_NAME,
            &mut info,
        );
        if code != 0 || info.is_null() {
            return None;
        }
        let dc = &*info;
        let name = if dc.Flags & DS_PDC_FLAG != 0
            && !dc.DomainControllerName.is_null()
            && !dc.DomainName.is_null()
            && dc
                .DomainName
                .to_string()
                .is_ok_and(|s| s.eq_ignore_ascii_case(domain))
        {
            dc.DomainControllerName.to_string().ok()
        } else {
            None
        };
        let _ = NetApiBufferFree(Some(info.cast()));
        name?
            .strip_prefix(r"\\")
            .filter(|dc| controller(dc, domain))
            .map(str::to_owned)
    }
}

pub(super) fn precise_utc(t: time::OffsetDateTime) -> String {
    format!(
        "{:02}/{:02}/{} · {:02}:{:02}:{:02} UTC",
        t.day(),
        t.month() as u8,
        t.year(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

// La liste provient du localisateur de contrôleurs Windows. Le pont ne
// fournit jamais de serveur. Une liste tronquée ne prouve aucune absence.
#[cfg(all(windows, not(test)))]
pub(super) fn locate(domain: &str, check: &dyn Fn() -> Result<()>) -> Result<(Vec<String>, bool)> {
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, HANDLE};
    use windows::Win32::NetworkManagement::NetManagement::NetApiBufferFree;
    use windows::Win32::Networking::ActiveDirectory::{DsGetDcCloseW, DsGetDcNextW, DsGetDcOpenW};
    struct Context(HANDLE);
    impl Drop for Context {
        fn drop(&mut self) {
            unsafe { DsGetDcCloseW(self.0) }
        }
    }
    check()?;
    let mut handle = HANDLE::default();
    let mut targets = vec![];
    unsafe {
        if DsGetDcOpenW(
            &HSTRING::from(domain),
            0,
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            0,
            &mut handle,
        ) != 0
            || handle.is_invalid()
        {
            return Ok((targets, false));
        }
        let ctx = Context(handle);
        let mut complete = true;
        for _ in 0..64 {
            check()?;
            let mut ptr = PWSTR::null();
            let status = DsGetDcNextW(ctx.0, None, None, Some(&mut ptr));
            if status == ERROR_NO_MORE_ITEMS.0 {
                return Ok((targets, complete));
            }
            if status != 0 {
                return Ok((targets, false));
            }
            if ptr.is_null() {
                complete = false;
                continue;
            }
            let name = ptr.to_string();
            let _ = NetApiBufferFree(Some(ptr.0.cast()));
            match name {
                Ok(v) if controller(&v, domain) => targets.push(v),
                _ => complete = false,
            }
        }
        Ok((targets, false))
    }
}
pub(super) fn others(domain: &str, first: &str, pdc: Option<&str>, list: Vec<String>) -> (Vec<String>, bool) {
    let mut targets = Vec::new();
    let mut complete = true;
    for name in list {
        if !controller(&name, domain) {
            complete = false;
            continue;
        }
        if name.eq_ignore_ascii_case(first)
            || pdc.is_some_and(|p| name.eq_ignore_ascii_case(p))
            || targets
                .iter()
                .any(|v: &String| v.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        if targets.len() >= 14 {
            complete = false;
            break;
        }
        targets.push(name);
    }
    (targets, complete)
}
fn logon_report(
    dc: &str,
    observed: &str,
    pdc: Option<&str>,
    mut other: impl FnMut(&str) -> Option<String>,
    targets: Vec<String>,
    complete: bool,
) -> Value {
    use super::recovery::filetime;
    let mut rows = Vec::new();
    let mut latest = None;
    let mut add = |name: &str, value: Option<&str>, primary: bool| {
        let time = value.and_then(filetime);
        latest = latest.max(time);
        rows.push(
            json!({"source":name,"pdc":primary,"unavailable":value.is_none(),
            "when":time.map(precise_utc).unwrap_or_default()}),
        );
    };
    let same = pdc.is_some_and(|v| v.eq_ignore_ascii_case(dc));
    add(dc, Some(observed), same);
    if let Some(name) = pdc.filter(|_| !same) {
        add(name, other(name).as_deref(), true);
    }
    for name in targets {
        add(&name, other(&name).as_deref(), false);
    }
    json!({"rows":rows,"latest":latest.map(precise_utc).unwrap_or_default(),"pdcKnown":pdc.is_some(),"locatorComplete":complete})
}
#[cfg(test)]
fn logon_view(dc: &str, observed: &str, pdc: Option<&str>, other: Option<&str>) -> Value {
    logon_report(
        dc,
        observed,
        pdc,
        |_| other.map(str::to_owned),
        vec![],
        false,
    )
}
// Pas d’agrégation entre utilisateurs ni entre contrôleurs. La lecture
// complémentaire ne restitue aucun identifiant, adresse ou texte d’événement.
fn correlate(events: &mut Value, failures: &Value) {
    events["failureLimited"] = json!(failures["limited"] == true);
    if let (Some(rows), Some(history)) =
        (events["rows"].as_array_mut(), failures["rows"].as_array())
    {
        for row in rows {
            let Some(at) = row["at"].as_i64() else {
                continue;
            };
            let count = history
                .iter()
                .filter_map(|f| f["at"].as_i64())
                .filter(|t| {
                    at.checked_sub(*t)
                        .is_some_and(|delta| (0..=BEFORE).contains(&delta))
                })
                .count();
            row["preauth"] = json!(count);
        }
    }
}
fn annotate_failures(result: &mut Value, bad_time: &str, count: Option<u32>) {
    let last = super::recovery::filetime(bad_time);
    result["lastBad"] = json!(last.map(precise_utc));
    result["badCount"] = json!(count);
    if let Some(rows) = result["rows"].as_array_mut() {
        for row in rows {
            if let (Some(t), Some(seconds)) = (last, row["at"].as_i64()) {
                let delta = seconds - t.unix_timestamp();
                if (0..=BEFORE).contains(&delta) {
                    row["nearby"] = json!(delta);
                }
            }
            if let Some(o) = row.as_object_mut() {
                o.remove("at");
            }
        }
    }
}

fn date(ticks: u64) -> Result<time::OffsetDateTime> {
    super::recovery::filetime(&ticks.to_string()).ok_or_else(|| UNREADABLE.into())
}
#[cfg(all(windows, not(test)))]
fn moment(ticks: u64) -> Result<i64> {
    date(ticks).map(|t| t.unix_timestamp())
}
pub(super) fn event(expected: &str, received: &str, ticks: u64, caller: &str) -> Data {
    if received != expected {
        return Err(UNREADABLE.into());
    }
    let t = date(ticks)?;
    let when = precise_utc(t);
    let caller = if hostname(caller) { caller } else { "" };
    Ok(json!({"when":when,"caller":caller,"at":t.unix_timestamp()}))
}
pub(super) fn limit(failures: bool) -> usize {
    if failures {
        100
    } else {
        LIMIT
    }
}
/// Verrouillages du compte, puis échecs Kerberos qui les précèdent. Un second
/// relevé refusé laisse les premiers et se dit.
#[cfg(any(windows, test))]
fn history(dc: &str, sid: &[u8], days: u64, check: &dyn Fn() -> Result<()>) -> Data {
    let mut events = journal::read(dc, sid, days, false, check)?;
    if events["rows"].as_array().is_some_and(|r| !r.is_empty()) {
        match journal::read(dc, sid, days, true, check) {
            Ok(failures) => correlate(&mut events, &failures),
            Err(_) => events["failureUnavailable"] = json!(true),
        }
    }
    Ok(events)
}

impl Directory {
    /// Lecture d’un contrôleur sous le compte d’annuaire, arrêtée au bout de 30 s.
    #[cfg(any(windows, test))]
    pub(super) fn signed<T: Send>(
        &self,
        stop: &(dyn Fn() -> bool + Sync),
        read: impl FnOnce(&dyn Fn() -> Result<()>) -> Result<T> + Send,
    ) -> Result<T> {
        self.with_account(super::Scope::Directory, |credential| {
            if credential.is_some_and(|c| !c.domain_account()) {
                return Err(super::CREDENTIAL.into());
            }
            super::system::with_user(credential, || {
                let started = Instant::now();
                read(&|| {
                    if stop() {
                        Err(browse::CANCELLED.into())
                    } else if started.elapsed() >= Duration::from_secs(30) {
                        Err(TIMEOUT.into())
                    } else {
                        Ok(())
                    }
                })
            })
        })
    }
    pub(crate) fn lockouts(&mut self, v: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.expire();
        permitted(false)?;
        let (request, account, lookup) = prepare(v)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (request, account, lookup);
            Err(super::WINDOWS.into())
        }
        #[cfg(any(windows, test))]
        self.signed(stop, |check| {
            let logons = lookup == Lookup::Logons;
            let user = super::ldap::lockout_target(&request, account, logons, None, check)?;
            check()?;
            if !controller(&user.dc, &active().domain) {
                return Err(
                    "Contrôleur non identifié dans le domaine actif. Journal non consulté."
                        .into(),
                );
            }
            let pdc = pdc(&active().domain);
            check()?;
            let mut result = match lookup {
                Lookup::Events(days) => {
                    let source = pdc.as_deref().unwrap_or(&user.dc);
                    let mut result =
                        history(source, &user.sid, days, check).map_err(|why| {
                            let role = if pdc.is_some() {
                                "Émulateur PDC"
                            } else {
                                "PDC non identifié, contrôleur de session"
                            };
                            format!("{role} · {source}. {why}")
                        })?;
                    result["pdc"] = json!(pdc.is_some());
                    result["days"] = json!(days);
                    if source.eq_ignore_ascii_case(&user.dc) {
                        annotate_failures(&mut result, &user.bad_time, user.bad_count);
                    } else if let Ok(other) = super::ldap::lockout_target(
                        &request,
                        account,
                        true,
                        Some(source),
                        check,
                    ) {
                        if other.sid == user.sid {
                            annotate_failures(&mut result, &other.bad_time, other.bad_count);
                        }
                    }
                    if let Some(rows) = result["rows"].as_array_mut() {
                        for v in rows {
                            if let Some(obj) = v.as_object_mut() {
                                obj.remove("at");
                            }
                        }
                    }
                    result
                }
                Lookup::Logons => {
                    let (located, complete) = locate(&active().domain, check)?;
                    let (targets, all) =
                        others(&active().domain, &user.dc, pdc.as_deref(), located);
                    logon_report(
                        &user.dc,
                        &user.last_logon,
                        pdc.as_deref(),
                        |dc| {
                            super::ldap::lockout_target(
                                &request,
                                account,
                                true,
                                Some(dc),
                                check,
                            )
                            .ok()
                            .filter(|found| found.sid == user.sid)
                            .map(|found| found.last_logon)
                        },
                        targets,
                        complete && all,
                    )
                }
            };
            match check() {
                Err(reason) if reason == TIMEOUT => result["timedOut"] = json!(true),
                other => other?,
            }
            result["id"] = v["id"].clone();
            Ok(result)
        })
    }
}

#[cfg(all(windows, not(test)))]
pub(super) mod journal {
    use super::*;
    use windows::core::{w, Error, HRESULT, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Security::{GetLengthSid, IsValidSid};
    use windows::Win32::System::EventLog::*;

    struct Handle(EVT_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = EvtClose(self.0);
            }
        }
    }

    fn failure(error: Error) -> String {
        let code = error.code();
        let is = |n| code == HRESULT::from_win32(n);
        if is(5) {
            "Accès refusé au journal Sécurité du contrôleur. Vérifiez le droit de lecture du compte d’annuaire.".into()
        } else if is(1326) || is(1909) {
            "Authentification refusée pour la lecture du journal Sécurité. Vérifiez le compte d’annuaire.".into()
        } else if is(1460) || is(258) {
            TIMEOUT.into()
        } else {
            "Journal Sécurité du contrôleur indisponible. Vérifiez Kerberos, l’accès distant au journal et les droits du compte.".into()
        }
    }

    fn text(value: &EVT_VARIANT) -> Result<String> {
        if value.Type != EvtVarTypeString.0 as u32 {
            return Err(UNREADABLE.into());
        }
        // La chaîne appartient au tampon de rendu et reste valide jusqu’à
        // la fin du traitement de cet événement.
        unsafe {
            let p = value.Anonymous.StringVal;
            if p.is_null() || p.len() > 1024 {
                return Err(UNREADABLE.into());
            }
            p.to_string().map_err(|_| UNREADABLE.into())
        }
    }

    /// Propriétés ciblées d’un événement. Jamais de texte intégral, de description
    /// localisée ou de XML de l’audit. La première est toujours la date.
    fn render<T>(
        context: &Handle,
        record: &Handle,
        wanted: usize,
        read: impl FnOnce(&[EVT_VARIANT]) -> Result<T>,
    ) -> Result<T> {
        let mut data = vec![EVT_VARIANT::default(); 2048];
        let (mut bytes, mut count) = (0, 0);
        unsafe {
            EvtRender(
                Some(context.0),
                record.0,
                EvtRenderEventValues.0,
                std::mem::size_of_val(data.as_slice()) as u32,
                Some(data.as_mut_ptr().cast()),
                &mut bytes,
                &mut count,
            )
            .map_err(failure)?;
            if count as usize != wanted || data[0].Type != EvtVarTypeFileTime.0 as u32 {
                return Err(UNREADABLE.into());
            }
        }
        read(&data[..wanted])
    }
    fn ticks(value: &EVT_VARIANT) -> u64 {
        unsafe { value.Anonymous.FileTimeVal }
    }
    /// Texte ou identifiant de sécurité écrit. `None` pour un champ absent.
    fn written(value: &EVT_VARIANT) -> Result<Option<String>> {
        if value.Type == EvtVarTypeNull.0 as u32 {
            return Ok(None);
        }
        if value.Type != EvtVarTypeSid.0 as u32 {
            return text(value).map(Some);
        }
        unsafe {
            let p = value.Anonymous.SidVal;
            if p.0.is_null() || !IsValidSid(p).as_bool() {
                return Err(UNREADABLE.into());
            }
            let bytes = std::slice::from_raw_parts(p.0.cast::<u8>(), GetLengthSid(p) as usize);
            changes::sid(bytes).map(Some).ok_or_else(|| UNREADABLE.into())
        }
    }

    // Le contexte Windows délégué est déjà actif. Aucun identifiant
    // explicite ni repli vers une autre méthode d’authentification.
    fn connect(dc: &str) -> Result<Handle> {
        let mut server: Vec<u16> = dc.encode_utf16().chain([0]).collect();
        let login = EVT_RPC_LOGIN {
            Server: PWSTR(server.as_mut_ptr()),
            Flags: EvtRpcLoginAuthKerberos.0,
            ..Default::default()
        };
        unsafe {
            EvtOpenSession(EvtRpcLogin, (&login as *const EVT_RPC_LOGIN).cast(), None, None)
        }
        .map(Handle)
        .map_err(failure)
    }
    /// Parcourt le journal Sécurité. `each` rend faux pour s’arrêter.
    fn visit(
        session: &Handle,
        query: &str,
        order: EVT_QUERY_FLAGS,
        paths: &[PCWSTR],
        check: &dyn Fn() -> Result<()>,
        each: &mut dyn FnMut(&[EVT_VARIANT]) -> Result<bool>,
    ) -> Result<()> {
        check()?;
        unsafe {
            let context = Handle(
                EvtCreateRenderContext(Some(paths), EvtRenderContextValues.0).map_err(failure)?,
            );
            let events = Handle(
                EvtQuery(
                    Some(session.0),
                    w!("Security"),
                    &HSTRING::from(query),
                    EvtQueryChannelPath.0 | order.0,
                )
                .map_err(failure)?,
            );
            loop {
                check()?;
                let mut record = [0isize];
                let mut count = 0;
                match EvtNext(events.0, &mut record, 5000, 0, &mut count) {
                    Err(e) if e.code() == HRESULT::from_win32(259) => return Ok(()),
                    Err(e) => return Err(failure(e)),
                    Ok(()) => (),
                }
                let handle = Handle(EVT_HANDLE(record[0]));
                if count != 1 || handle.0.is_invalid() {
                    return Err(UNREADABLE.into());
                }
                if !render(&context, &handle, paths.len(), &mut *each)? {
                    return Ok(());
                }
            }
        }
    }

    /// Événements de modification, du plus récent au plus ancien, puis la date
    /// du premier événement encore gardé par ce contrôleur.
    pub(in crate::directory) fn changes(
        dc: &str,
        sid: &str,
        days: u64,
        check: &dyn Fn() -> Result<()>,
    ) -> Result<(Vec<changes::Raw>, bool, Option<i64>)> {
        let session = connect(dc)?;
        let names = ["System/TimeCreated/@SystemTime", "System/EventID"]
            .map(str::to_owned)
            .into_iter()
            .chain(changes::FIELDS.map(|f| format!("EventData/Data[@Name='{f}']")))
            .map(|path| HSTRING::from(format!("Event/{path}")))
            .collect::<Vec<_>>();
        let paths = names.iter().map(|n| PCWSTR(n.as_ptr())).collect::<Vec<_>>();
        let (mut rows, mut limited) = (vec![], false);
        let read = visit(
            &session,
            &changes::filter(sid, days)?,
            EvtQueryReverseDirection,
            &paths,
            check,
            &mut |data| {
                if rows.len() == changes::LIMIT {
                    limited = true;
                    return Ok(false);
                }
                if data[1].Type != EvtVarTypeUInt16.0 as u32 {
                    return Err(UNREADABLE.into());
                }
                let mut raw = changes::Raw {
                    id: unsafe { data[1].Anonymous.UInt16Val }.into(),
                    at: moment(ticks(&data[0]))?,
                    ..Default::default()
                };
                for (slot, value) in raw.fields.iter_mut().zip(&data[2..]) {
                    *slot = written(value)?;
                }
                rows.push(raw);
                Ok(true)
            },
        );
        match read {
            // Les gestes les plus récents sont déjà lus.
            Err(why) if why == TIMEOUT && !rows.is_empty() => return Ok((rows, true, None)),
            other => other?,
        }
        let mut oldest = None;
        let first = visit(&session, "*", EvtQueryForwardDirection, &paths[..1], check, &mut |data| {
            oldest = Some(moment(ticks(&data[0]))?);
            Ok(false)
        });
        match first {
            Err(why) if why == browse::CANCELLED => Err(why),
            _ => Ok((rows, limited, oldest)),
        }
    }

    fn project(data: &[EVT_VARIANT], expected: &str) -> Data {
        let sid = written(&data[1])?.ok_or(UNREADABLE)?;
        let caller = written(&data[2])?.unwrap_or_default();
        event(expected, &sid, ticks(&data[0]), &caller)
    }

    pub(super) fn read(
        dc: &str,
        sid: &[u8],
        days: u64,
        failed: bool,
        check: &dyn Fn() -> Result<()>,
    ) -> Data {
        let limit = limit(failed);
        let query = if failed {
            event_filter(sid, days, true)?
        } else {
            filter(sid, days)?
        };
        let expected = sid_text(sid)?;
        let paths = [
            w!("Event/System/TimeCreated/@SystemTime"),
            w!("Event/EventData/Data[@Name='TargetSid']"),
            // Schéma Microsoft de l’événement 4740 : l’ordinateur appelant
            // est enregistré sous TargetDomainName.
            w!("Event/EventData/Data[@Name='TargetDomainName']"),
        ];
        let (mut rows, mut limited) = (Vec::new(), false);
        check()?;
        visit(&connect(dc)?, &query, EvtQueryReverseDirection, &paths, check, &mut |data| {
            if rows.len() == limit {
                limited = true;
                return Ok(false);
            }
            rows.push(project(data, &expected)?);
            Ok(true)
        })?;
        Ok(json!({"source":dc,"rows":rows,"limited":limited}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Value {
        json!({"action":"DirectoryLockouts","account":"exemple",
            "dn":format!("CN=Exemple,OU=Test,{}",active().scope),
            "id":"01010101-0101-0101-0101-010101010101"})
    }
    fn sid() -> Vec<u8> {
        let mut data = vec![1, 5, 0, 0, 0, 0, 0, 5];
        for n in [21u32, 100, 200, 300, 1234] {
            data.extend(n.to_le_bytes());
        }
        data
    }
    #[test]
    fn only_a_scoped_user_and_no_external_target() {
        let raw = request();
        assert!(prepare(&raw).is_ok());
        for (k, v) in [
            ("server", "dc.example.test"),
            ("sid", "other"),
            ("query", "*"),
            ("kind", "group"),
            ("dn", "CN=Outside,DC=elsewhere"),
            ("account", ""),
            ("id", "invalid"),
        ] {
            let mut bad = raw.clone();
            bad[k] = json!(v);
            assert!(prepare(&bad).is_err());
        }
        assert_eq!(
            Directory::default().lockouts(&raw, &|| true),
            Err(browse::CANCELLED.into())
        );
    }
    #[test]
    fn periods_and_logon_modes_are_exclusive_and_bounded() {
        let mut v = request();
        for days in [1u64, 3, 7, 30] {
            v["days"] = json!(days);
            assert_eq!(prepare(&v).unwrap().2, Lookup::Events(days));
            assert!(filter(&sid(), days)
                .unwrap()
                .contains(&(days * 86_400_000).to_string()));
        }
        for invalid in [json!(0), json!(5), json!("7"), json!(31), json!(null)] {
            v["days"] = invalid;
            assert!(prepare(&v).is_err());
        }
        v["logons"] = json!(true);
        assert!(prepare(&v).is_err());
        v.as_object_mut().unwrap().remove("days");
        assert_eq!(prepare(&v).unwrap().2, Lookup::Logons);
        v["server"] = json!("other.example.test");
        assert!(prepare(&v).is_err());
    }

    #[test]
    fn last_seen_is_the_maximum_and_proximity_never_infers_causation() {
        let (names, complete) = others(
            "example.test",
            "dc.example.test",
            None,
            vec![
                "DC.example.test".into(),
                "dc2.example.test".into(),
                "dc.external.test".into(),
            ],
        );
        assert!(!complete);
        assert_eq!(names, ["dc2.example.test"]);
        let view = logon_report(
            "dc.example.test",
            "0",
            None,
            |_| Some("116445600000000000".into()),
            names,
            false,
        );
        assert_eq!(view["latest"], view["rows"][1]["when"]);
        let mut v = json!({"rows":[{"at":-1},{"at":5},{"at":301}]});
        annotate_failures(&mut v, "116444736000000000", Some(2));
        assert_eq!(v["rows"][1]["nearby"], 5);
        assert!(v["rows"][0]["nearby"].is_null() && v["rows"][2]["nearby"].is_null());
        assert!(!v.to_string().contains("\"at\""));
    }
    #[test]
    fn logons_preserve_unknowns_and_deduplicate_the_session_controller() {
        let earlier = "116444736000000000";
        let later = "116445600000000000";
        let host = "dc-a.example.test";
        let other = "dc-b.example.test";
        let one = logon_view(host, earlier, Some("DC-A.example.test"), None);
        assert_eq!(one["rows"].as_array().unwrap().len(), 1);
        assert_eq!(one["rows"][0]["pdc"], true);
        let two = logon_view(host, earlier, Some(other), Some(later));
        assert_eq!(two["rows"].as_array().unwrap().len(), 2);
        assert_eq!(two["latest"], two["rows"][1]["when"]);
        assert!(two["latest"].as_str().unwrap().starts_with("02/01/1970"));
        let unavailable = logon_view(host, "0", Some(other), None);
        assert_eq!(unavailable["latest"], "");
        assert_eq!(unavailable["rows"][1]["unavailable"], true);
        assert_eq!(logon_view(host, "", None, None)["pdcKnown"], false);
    }

    #[test]
    fn controller_must_belong_to_the_same_domain() {
        for name in [
            "example.test",
            "dc.other.example.test",
            "dc.example.test.invalid",
            "dc\\path.example.test",
            "dc..example.test",
            "dc.example.test:42",
            ".example.test",
            "",
        ] {
            assert!(!controller(name, "example.test"));
        }
        assert!(controller("DC-1.EXAMPLE.TEST", "example.test"));
    }
    #[test]
    fn failed_preauth_is_scoped_to_the_same_sid_and_five_preceding_minutes() {
        let q = event_filter(&sid(), 1, true).unwrap();
        assert!(q.contains("EventID=4771") && q.contains("TargetSid") && !q.contains("4740"));
        let mut events = json!({"rows":[{"at":310},{"at":720}]});
        let history =
            json!({"limited":true,"rows":[{"at":9},{"at":10},{"at":300},{"at":311},{"at":720}]});
        correlate(&mut events, &history);
        assert_eq!(events["rows"][0]["preauth"], 2);
        assert_eq!(events["rows"][1]["preauth"], 1);
        assert_eq!(events["failureLimited"], true);
    }
    #[test]
    fn single_user_audit_and_no_fields_from_other_events() {
        let raw = sid();
        let expected = "S-1-5-21-100-200-300-1234";
        assert_eq!(sid_text(&raw).unwrap(), expected);
        let query = filter(&raw, 1).unwrap();
        assert!(
            query.contains("EventID=4740")
                && query.contains("86400000")
                && query.contains(expected)
        );
        let mut bad = raw.clone();
        bad[1] = 4;
        assert!(filter(&bad, 1).is_err() && filter(&raw[..27], 1).is_err());
        let tick = 116_444_736_010_000_000;
        assert!(event(expected, "different", tick, "PC-1").is_err());
        assert!(event(expected, expected, 0, "PC-1").is_err());
        assert_eq!(
            event(expected, expected, tick, "PC-1").unwrap(),
            json!({"when":"01/01/1970 · 00:00:01 UTC","caller":"PC-1","at":1})
        );
        for caller in ["<tag>", "-", "line\nbreak", "a/b", ""] {
            assert_eq!(
                event(expected, expected, tick, caller).unwrap()["caller"],
                ""
            );
        }
    }
}
