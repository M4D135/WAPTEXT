//! Les documents de travail restent liés au profil Windows, au compte et au
//! périmètre. Aucun chemin, nom de fichier ou octet de stockage ne vient du DOM.
use super::*;
const INVALID: &str = "Espace local illisible. Le fichier existant est conservé.";
const STALE: &str = "L’espace local a changé. Rouvrez-le avant de modifier les relevés.";
const LIMIT: usize = 4 * 1024 * 1024;
const REMAINING_ACCOUNTS: &str = "remainingAccounts";
pub(crate) const MAX_BACKUPS: usize = 30;

#[cfg(any(test, not(windows)))]
#[derive(Clone)]
struct LocalBackup {
    id: String,
    date: String,
    time: String,
    kind: String,
    document: Value,
}

#[cfg(any(test, not(windows)))]
#[derive(Clone)]
struct LocalState {
    document: Value,
    backups: Vec<LocalBackup>,
    last_backup: Option<String>,
}

#[cfg(any(test, not(windows)))]
impl LocalState {
    fn new() -> Self {
        Self {
            document: empty(),
            backups: Vec::new(),
            last_backup: None,
        }
    }
}

#[cfg(any(test, not(windows)))]
thread_local! {static LOCAL: std::cell::RefCell<std::collections::BTreeMap<String, LocalState>> = Default::default();}

#[cfg(not(any(test, windows)))]
thread_local! {static BACKUP_ID_COUNTER: std::cell::Cell<u64> = Default::default();}

/// Constat du banc : nature et date des copies, tous profils confondus.
#[cfg(test)]
pub(crate) fn copies_locales() -> Vec<String> {
    LOCAL.with_borrow(|profils| {
        profils
            .values()
            .flat_map(|p| &p.backups)
            .map(|b| format!("{} {}T{}", b.kind, b.date, b.time))
            .collect()
    })
}

fn empty() -> Value {
    json!({"revision":0,"data":{}})
}

fn is_initial(document: &Value) -> bool {
    document["revision"].as_u64() == Some(0)
        && document["data"]
            .as_object()
            .map(|object| object.is_empty())
            .unwrap_or(false)
}

fn valid_document(document: &Value) -> bool {
    document["revision"].as_u64().is_some()
        && document["data"].is_object()
        && document["data"].to_string().len() <= LIMIT
}

pub(crate) fn backup_enabled(data: &Value) -> bool {
    match data.get("backup") {
        Some(Value::Bool(enabled)) => *enabled,
        Some(Value::Object(_)) => data["backup"]["enabled"].as_bool().unwrap_or(false),
        _ => false,
    }
}

pub(crate) fn backup_limit(data: &Value) -> usize {
    let max = match data.get("backup") {
        Some(Value::Object(_)) => data["backup"]["max"].as_u64().unwrap_or(MAX_BACKUPS as u64),
        _ => MAX_BACKUPS as u64,
    };
    max.clamp(1, MAX_BACKUPS as u64) as usize
}

pub(crate) fn backup_days(data: &Value) -> u64 {
    data["backup"]["days"].as_u64().unwrap_or(1).clamp(1, 30)
}
fn calendar_day(raw: &str) -> Option<time::Date> {
    let mut parts = raw.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = time::Month::try_from(parts.next()?.parse::<u8>().ok()?).ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    time::Date::from_calendar_date(year, month, day).ok()
}
pub(crate) fn backup_hours(data: &Value) -> u64 {
    data["backup"]["hours"]
        .as_u64()
        .unwrap_or_else(|| backup_days(data) * 24)
        .clamp(1, 720)
}
fn timestamp(raw: &str) -> Option<time::PrimitiveDateTime> {
    let (date, at) = raw.split_once('T').unwrap_or((raw, "00:00:00"));
    let mut parts = at.split(':');
    let t = time::Time::from_hms(
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    )
    .ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(calendar_day(date)?.with_time(t))
}
fn covered(data: &Value, last: &str, today: &str) -> bool {
    let (Some(a), Some(b)) = (timestamp(last), timestamp(today)) else {
        return false;
    };
    if b < a {
        return false;
    }
    if data["backup"]["hours"].is_u64() {
        (b - a).whole_hours() < backup_hours(data) as i64
    } else {
        // Préserver le calendrier UTC des réglages existants.
        (b.date() - a.date()).whole_days() < backup_days(data) as i64
    }
}
fn defer(data: &Value, last: &str, today: &str) -> bool {
    // Une horloge en retard ne provoque ni rotation ni boucle de copies.
    last > today || covered(data, last, today)
}
fn should_auto_backup(
    current: &Value,
    data: &Value,
    last_backup: Option<&str>,
    today: &str,
) -> bool {
    backup_enabled(data)
        && !is_initial(current)
        && !last_backup.is_some_and(|last| defer(data, last, today))
}

/// Le contrôleur vérifie les échéances sur sa file native, jamais dans
/// une tâche système ou pendant une opération en cours.
#[derive(Default)]
pub(crate) struct BackupClock {
    next: Option<crate::clock::Instant>,
}
impl BackupClock {
    pub(crate) fn poll(&mut self, now: crate::clock::Instant, mut run: impl FnMut() -> bool) {
        if self.next.is_some_and(|next| now < next) {
            return;
        }
        let secs = if self.next.is_none() || run() {
            60
        } else {
            900
        };
        self.next = now.checked_add(std::time::Duration::from_secs(secs));
    }
}

fn require_current_revision(req: &Value, current: &Value) -> Result<()> {
    if !current["data"].is_object() {
        return Err(INVALID.into());
    }
    let version = current["revision"].as_u64().ok_or(INVALID)?;
    if req["expected"].as_u64() != Some(version) {
        return Err(STALE.into());
    }
    Ok(())
}

fn backup_request_id(req: &Value) -> Option<String> {
    if let Some(id) = req["backup"].as_str() {
        return Some(id.to_string());
    }
    req["id"].as_str().map(ToOwned::to_owned)
}

fn days_to_civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 {
        (mp + 3) as u32
    } else {
        (mp - 9) as u32
    };
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

fn date_key_from_epoch_secs(secs: u64) -> String {
    let (year, month, day) = days_to_civil((secs / 86400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

fn time_key_from_epoch_secs(secs: u64) -> String {
    let remainder = secs % 86400;
    format!(
        "{:02}:{:02}:{:02}",
        remainder / 3600,
        (remainder % 3600) / 60,
        remainder % 60
    )
}

fn now_date_time() -> (String, String) {
    let secs = crate::clock::utc().unix_timestamp().max(0) as u64;
    (
        date_key_from_epoch_secs(secs),
        time_key_from_epoch_secs(secs),
    )
}

fn today_key() -> String {
    let (date, at) = now_date_time();
    format!("{date}T{at}")
}

pub(crate) fn future_backup(entries: &[Value]) -> bool {
    let today = today_key();
    entries.iter().any(|e| {
        e["kind"] != "unreadable" && format!("{}T{}", field(e, "date"), field(e, "time")) > today
    })
}
fn new_backup_id() -> Result<String> {
    #[cfg(any(test, windows))]
    {
        use ring::rand::{SecureRandom, SystemRandom};
        let mut random = [0u8; 16];
        SystemRandom::new().fill(&mut random).map_err(|_| INVALID)?;
        return Ok(random.iter().map(|byte| format!("{byte:02x}")).collect());
    }
    #[cfg(not(any(test, windows)))]
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let counter = BACKUP_ID_COUNTER.with(|cell| {
            let value = cell.get().wrapping_add(1);
            cell.set(value);
            value
        });
        let value = nanos ^ ((counter as u128) << 64) ^ ((std::process::id() as u128) << 32);
        Ok(format!("{value:032x}"))
    }
}

pub(crate) fn is_safe_backup_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn backup_file_name(owner: &str, date: &str, time: &str, id: &str) -> String {
    format!(
        "Annuaire-{owner}.backup-{}-{}-{id}.bin",
        date.replace('-', ""),
        time.replace(':', "")
    )
}

struct BackupName {
    id: String,
    date: String,
    time: String,
}

fn parse_backup_name(name: &str, owner: &str) -> Option<BackupName> {
    let prefix = format!("Annuaire-{owner}.backup-");
    let rest = name.strip_prefix(&prefix)?.strip_suffix(".bin")?;
    if !rest.is_ascii() || rest.len() != 8 + 1 + 6 + 1 + 32 {
        return None;
    }
    let (date_part, rest) = rest.split_at(8);
    if !date_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if !rest.starts_with('-') {
        return None;
    }
    let rest = &rest[1..];
    let (time_part, rest) = rest.split_at(6);
    if !time_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if !rest.starts_with('-') {
        return None;
    }
    let id = &rest[1..];
    if !is_safe_backup_id(id) {
        return None;
    }
    let month: u32 = date_part[4..6].parse().ok()?;
    let day: u32 = date_part[6..8].parse().ok()?;
    let hour: u32 = time_part[0..2].parse().ok()?;
    let minute: u32 = time_part[2..4].parse().ok()?;
    let second: u32 = time_part[4..6].parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    Some(BackupName {
        id: id.to_string(),
        date: format!(
            "{}-{}-{}",
            &date_part[0..4],
            &date_part[4..6],
            &date_part[6..8]
        ),
        time: format!(
            "{}:{}:{}",
            &time_part[0..2],
            &time_part[2..4],
            &time_part[4..6]
        ),
    })
}

// La progression d’une série ne doit jamais revenir à un état antérieur.
// Les copies manuelles, automatiques et de protection l’excluent toutes.
fn backup_document(document: &Value) -> Value {
    let mut copy = document.clone();
    if let Some(data) = copy["data"].as_object_mut() {
        data.remove(REMAINING_ACCOUNTS);
    }
    copy
}

fn backup_wrapper(id: &str, date: &str, kind: &str, document: &Value) -> Value {
    let mut wrapper =
        json!({"version":1,"id": id, "date": date, "kind": kind, "revision": document["revision"]});
    wrapper["document"] = backup_document(document);
    wrapper
}

fn validate_backup_wrapper(wrapper: &Value, id: &str) -> Result<Value> {
    if wrapper["id"].as_str() != Some(id) || wrapper.get("version").is_some_and(|v| *v != 1) {
        return Err(INVALID.into());
    }
    let date = wrapper["date"].as_str().ok_or(INVALID)?;
    if calendar_day(date).is_none()
        || date.len() != 10
        || date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
    {
        return Err(INVALID.into());
    }
    let kind = wrapper["kind"].as_str().ok_or(INVALID)?;
    if !["manual", "auto", "safety"].contains(&kind) {
        return Err(INVALID.into());
    }
    let document = &wrapper["document"];
    if !valid_document(document) || wrapper["revision"] != document["revision"] {
        return Err(INVALID.into());
    }
    Ok(document.clone())
}

fn backup_metadata(id: &str, date: &str, time: &str, kind: &str, revision: u64) -> Value {
    json!({"id": id, "date": date, "time": time, "kind": kind, "revision": revision})
}

// Le navigateur ne fournit jamais une liste de fichiers à effacer. Avant le
// premier retrait, recalculer la rotation depuis le profil et le relevé natif.
pub(crate) fn excess(entries: &[Value], keep: usize) -> Vec<&Value> {
    entries
        .iter()
        .filter(|v| v["kind"] != "unreadable")
        .skip(keep.max(1))
        .collect()
}
fn trim_plan(current: &Value, req: &Value, actual: &Value) -> Result<Vec<String>> {
    require_current_revision(req, current)?;
    if req["entries"] != *actual {
        return Err(STALE.into());
    }
    let list = actual.as_array().ok_or(INVALID)?;
    let mut unique = std::collections::BTreeSet::new();
    if list.iter().any(|entry| {
        entry["id"]
            .as_str()
            .is_none_or(|id| !is_safe_backup_id(id) || !unique.insert(id))
    }) {
        return Err(INVALID.into());
    }
    let old = excess(list, backup_limit(&current["data"]));
    if old.is_empty() {
        return Err(STALE.into());
    }
    old.into_iter()
        .map(|v| {
            v["id"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| INVALID.into())
        })
        .collect()
}
fn summary(mut entry: Value, doc: &Value) -> Value {
    let snapshots = &doc["data"]["snapshots"];
    entry["copies"] = json!(snapshots.as_array().map_or(0, Vec::len));
    entry["objects"] = json!(snapshots[0]["rows"].as_array().map_or(0, Vec::len));
    entry
}
fn change(current: &Value, req: &Value) -> Data {
    let version = current["revision"].as_u64().ok_or(INVALID)?;
    if !current["data"].is_object() {
        return Err(INVALID.into());
    }
    if req["op"] == "load" {
        return Ok(current.clone());
    }
    if req["op"] != "save" || req["expected"] != version || !req["data"].is_object() {
        return Err(STALE.into());
    }
    if req["data"].to_string().len() > LIMIT {
        return Err(
            "Espace local plein. Retirez des données depuis Entretien, puis recommencez.".into(),
        );
    }
    Ok(json!({"revision":version.checked_add(1).ok_or(INVALID)?,"data":req["data"]}))
}

// Un identifiant aléatoire lie les fragments DPAPI à la même écriture.
// Chaque fragment contient aussi le propriétaire, le nombre et sa position.
#[cfg(any(test, windows))]
fn encode(data: &Value, owner: &str, seal: impl Fn(&str) -> Result<String>) -> Result<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut random = [0u8; 16];
    SystemRandom::new().fill(&mut random).map_err(|_| INVALID)?;
    let id = STANDARD.encode(random);
    let text = STANDARD.encode(data.to_string());
    let chunks = text.as_bytes().chunks(100_000);
    let total = chunks.len();
    let mut result = Vec::new();
    for (i, c) in chunks.enumerate() {
        let body = std::str::from_utf8(c).map_err(|_| INVALID)?;
        result.push(seal(&format!("desk1:{owner}:{id}:{total}:{i}:{body}"))?);
    }
    Ok(result.join("\n"))
}
#[cfg(any(test, windows))]
fn decode(text: &str, owner: &str, open: impl Fn(&str) -> Result<String>) -> Data {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let count = text.lines().count();
    if !(1..=60).contains(&count) {
        return Err(INVALID.into());
    }
    let mut all = String::new();
    let mut id = String::new();
    for (i, line) in text.lines().enumerate() {
        if line.len() > 500_000 {
            return Err(INVALID.into());
        }
        let plain = open(line).map_err(|_| INVALID)?;
        if i == 0 {
            id = plain.split(':').nth(2).ok_or(INVALID)?.to_string()
        }
        let header = format!("desk1:{owner}:{id}:{count}:{i}:");
        all.push_str(plain.strip_prefix(&header).ok_or(INVALID)?);
    }
    let bytes = STANDARD.decode(all).map_err(|_| INVALID)?;
    serde_json::from_slice(&bytes).map_err(|_| INVALID.into())
}

#[cfg(any(test, not(windows)))]
fn local_backup_list(state: &LocalState) -> Value {
    let backups = state
        .backups
        .iter()
        .rev()
        .map(|backup| {
            summary(
                backup_metadata(
                    &backup.id,
                    &backup.date,
                    &backup.time,
                    &backup.kind,
                    backup.document["revision"].as_u64().unwrap_or(0),
                ),
                &backup.document,
            )
        })
        .collect::<Vec<_>>();
    json!(backups)
}

#[cfg(any(test, not(windows)))]
fn create_local_backup(state: &mut LocalState, kind: &str, limit: usize) -> Result<Value> {
    if !valid_document(&state.document) || is_initial(&state.document) {
        return Err(INVALID.into());
    }
    let id = new_backup_id()?;
    let (date, time) = now_date_time();
    let revision = state.document["revision"].as_u64().ok_or(INVALID)?;
    state.backups.push(LocalBackup {
        id: id.clone(),
        date: date.clone(),
        time: time.clone(),
        kind: kind.to_string(),
        document: backup_document(&state.document),
    });
    state.last_backup = Some(format!("{date}T{time}"));
    if kind != "safety" {
        let mut remove = state
            .backups
            .iter()
            .filter(|b| b.kind != "safety")
            .count()
            .saturating_sub(limit);
        state.backups.retain(|b| {
            if b.kind == "safety" || remove == 0 {
                return true;
            }
            remove -= 1;
            false
        });
    }
    Ok(backup_metadata(&id, &date, &time, kind, revision))
}

#[cfg(any(test, not(windows)))]
fn restore_local_backup(state: &mut LocalState, req: &Value) -> Result<Value> {
    require_current_revision(req, &state.document)?;
    let id = backup_request_id(req).ok_or(INVALID)?;
    if !is_safe_backup_id(&id) {
        return Err(INVALID.into());
    }
    let target = state
        .backups
        .iter()
        .find(|backup| backup.id == id)
        .cloned()
        .ok_or(INVALID)?;
    if !valid_document(&target.document) {
        return Err(INVALID.into());
    }
    let restored = restored_revision(&state.document, target.document)?;
    let limit = backup_limit(&state.document["data"]);
    create_local_backup(state, "safety", limit)?;
    state.document = restored.clone();
    Ok(restored)
}

// Réutiliser la révision sauvegardée permettrait à une autre fenêtre
// antérieure à la restauration d'écraser les nouvelles données.
fn restored_revision(current: &Value, mut restored: Value) -> Data {
    let n = current["revision"]
        .as_u64()
        .and_then(|n| n.checked_add(1))
        .ok_or(INVALID)?;
    restored["revision"] = json!(n);
    // Ignorer également une liste incluse par une ancienne version ou
    // une autre source d’archives. Seul le document actif fait foi.
    let data = restored["data"].as_object_mut().ok_or(INVALID)?;
    if let Some(remaining) = current["data"].get(REMAINING_ACCOUNTS) {
        data.insert(REMAINING_ACCOUNTS.to_string(), remaining.clone());
    } else {
        data.remove(REMAINING_ACCOUNTS);
    }
    if !valid_document(&restored) {
        return Err("L’espace restauré et la progression en cours dépassent la capacité locale. Aucune modification.".into());
    }
    Ok(restored)
}

#[cfg(any(test, windows))]
struct BackupFile {
    id: String,
    date: String,
    time: String,
    written: Option<std::time::SystemTime>,
    path: std::path::PathBuf,
}

#[cfg(any(test, windows))]
fn scan_backup_files(dir: &std::path::Path, owner: &str) -> Result<Vec<BackupFile>> {
    #[cfg(windows)]
    use std::os::windows::fs::MetadataExt;
    let mut files = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(files),
        Err(_) => return Err(INVALID.into()),
    };
    for entry in entries {
        let entry = entry.map_err(|_| INVALID)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(parsed) = parse_backup_name(&name, owner) else {
            continue;
        };
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path).map_err(|_| INVALID)?;
        if !metadata.is_file() {
            continue;
        }
        #[cfg(windows)]
        if metadata.file_attributes() & 0x400 != 0 {
            continue;
        }
        files.push(BackupFile {
            id: parsed.id,
            date: parsed.date,
            time: parsed.time,
            written: metadata.modified().ok(),
            path,
        });
    }
    files.sort_by(|left, right| {
        left.date
            .cmp(&right.date)
            .then_with(|| left.time.cmp(&right.time))
            .then_with(|| left.written.cmp(&right.written))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(files)
}

#[cfg(any(test, windows))]
fn prune_backups_on_disk(files: &[BackupFile], limit: usize, latest: &str) -> Result<()> {
    if !files.iter().any(|file| file.id == latest) {
        return Err(INVALID.into());
    }
    if files.len() <= limit {
        return Ok(());
    }
    // Deux copies peuvent porter la même seconde UTC. La copie de protection
    // tout juste vérifiée est conservée indépendamment du tri des identifiants.
    for file in files
        .iter()
        .filter(|file| file.id != latest)
        .take(files.len() - limit)
    {
        match std::fs::remove_file(&file.path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(INVALID.into()),
        }
    }
    Ok(())
}

#[cfg(windows)]
fn has_recent_backup(dir: &std::path::Path, owner: &str, data: &Value, date: &str) -> Result<bool> {
    Ok(scan_backup_files(dir, owner)?.iter().rev().any(|file| {
        defer(data, &format!("{}T{}", file.date, file.time), date)
            && verified_backup(file, owner).is_ok()
    }))
}

#[cfg(windows)]
fn load_backup_wrapper(path: &std::path::Path, owner: &str, expected_id: &str) -> Result<Value> {
    use std::os::windows::fs::MetadataExt;
    let metadata = std::fs::symlink_metadata(path).map_err(|_| INVALID)?;
    if !metadata.is_file()
        || metadata.file_attributes() & 0x400 != 0
        || metadata.len() >= 30_000_000
    {
        return Err(INVALID.into());
    }
    let text = std::fs::read_to_string(path).map_err(|_| INVALID)?;
    let wrapper = decode(&text, owner, crate::native::unseal_directory)?;
    validate_backup_wrapper(&wrapper, expected_id)?;
    Ok(wrapper)
}

#[cfg(windows)]
fn verified_backup(file: &BackupFile, owner: &str) -> Result<Value> {
    let wrapper = load_backup_wrapper(&file.path, owner, &file.id)?;
    if wrapper["date"].as_str() != Some(file.date.as_str())
        || wrapper
            .get("time")
            .is_some_and(|value| value.as_str() != Some(file.time.as_str()))
    {
        return Err(INVALID.into());
    }
    Ok(wrapper)
}

#[cfg(windows)]
fn rotate_verified(dir: &std::path::Path, owner: &str, limit: usize, latest: &str) -> Result<()> {
    let mut files = scan_backup_files(dir, owner)?;
    // Un fichier illisible ne remplace jamais une sauvegarde utilisable.
    if files.len() > limit {
        files.retain(|file| verified_backup(file, owner).is_ok_and(|v| v["kind"] != "safety"));
        prune_backups_on_disk(&files, limit, latest)?;
    }
    Ok(())
}
#[cfg(windows)]
fn create_backup_on_disk(
    dir: &std::path::Path,
    owner: &str,
    document: &Value,
    kind: &str,
    limit: usize,
) -> Result<Value> {
    if !valid_document(document) || is_initial(document) {
        return Err(INVALID.into());
    }
    for _ in 0..8 {
        let id = new_backup_id()?;
        let (date, time) = now_date_time();
        let path = dir.join(backup_file_name(owner, &date, &time, &id));
        match std::fs::symlink_metadata(&path) {
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(INVALID.into()),
        }
        let mut wrapper = backup_wrapper(&id, &date, kind, document);
        wrapper["time"] = json!(time);
        let sealed = encode(&wrapper, owner, crate::native::seal_directory)?;
        crate::profile::atomic_write(&path, sealed.as_bytes())?;
        if std::fs::read_to_string(&path).map_err(|_| INVALID)? != sealed {
            return Err(INVALID.into());
        }
        // Une relecture protégée doit réussir avant la moindre rotation.
        let check = load_backup_wrapper(&path, owner, &id)?;
        if check != wrapper {
            return Err(INVALID.into());
        }
        if kind != "safety" {
            rotate_verified(dir, owner, limit, &id)?;
        }
        return Ok(backup_metadata(
            &id,
            &date,
            &time,
            kind,
            document["revision"].as_u64().ok_or(INVALID)?,
        ));
    }
    Err(INVALID.into())
}

#[cfg(windows)]
fn list_backups_on_disk(dir: &std::path::Path, owner: &str) -> Result<Value> {
    let mut files = scan_backup_files(dir, owner)?;
    files.reverse();
    let mut result = Vec::new();
    for file in files {
        if let Ok(wrapper) = verified_backup(&file, owner) {
            let doc = &wrapper["document"];
            let item = backup_metadata(
                &file.id,
                &file.date,
                &file.time,
                wrapper["kind"].as_str().ok_or(INVALID)?,
                doc["revision"].as_u64().ok_or(INVALID)?,
            );
            result.push(summary(item, doc));
        } else {
            result
                .push(json!({"id":file.id,"date":file.date,"time":file.time,"kind":"unreadable"}));
        }
    }
    Ok(json!(result))
}

#[cfg(windows)]
fn restore_backup_on_disk(
    dir: &std::path::Path,
    owner: &str,
    current: &Value,
    req: &Value,
) -> Result<Value> {
    require_current_revision(req, current)?;
    let id = backup_request_id(req).ok_or(INVALID)?;
    if !is_safe_backup_id(&id) {
        return Err(INVALID.into());
    }
    let file = scan_backup_files(dir, owner)?
        .into_iter()
        .find(|file| file.id == id)
        .ok_or(INVALID)?;
    let restored = verified_backup(&file, owner)?["document"].take();
    if !valid_document(&restored) {
        return Err(INVALID.into());
    }
    let restored = restored_revision(current, restored)?;
    create_backup_on_disk(
        dir,
        owner,
        current,
        "safety",
        backup_limit(&current["data"]),
    )?;
    let path = dir.join(format!("Annuaire-{owner}.bin"));
    let sealed = encode(&restored, owner, crate::native::seal_directory)?;
    crate::profile::atomic_write(&path, sealed.as_bytes())?;
    if std::fs::read_to_string(&path).map_err(|_| INVALID)? != sealed {
        return Err(INVALID.into());
    }
    // La protection est hors rotation. Une restauration ne retire aucune archive.
    Ok(restored)
}

#[cfg(windows)]
fn desk_on_disk(config: &std::path::Path, owner: &str, req: &Value, maintenance: bool) -> Data {
    use std::{fs, os::windows::fs::MetadataExt};
    let dir = config.parent().ok_or(INVALID)?;
    let path = dir.join(format!("Annuaire-{owner}.bin"));
    let current = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() < 30_000_000 => decode(
            &fs::read_to_string(&path).map_err(|_| INVALID)?,
            owner,
            crate::native::unseal_directory,
        )?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => empty(),
        _ => return Err(INVALID.into()),
    };
    if req["op"] == "load" {
        if maintenance && req["catchUp"] == true {
            let data = &current["data"];
            let today = today_key();
            if should_auto_backup(&current, data, None, &today)
                && !has_recent_backup(dir, owner, data, &today)?
            {
                create_backup_on_disk(dir, owner, &current, "auto", backup_limit(data))?;
            }
        }
        return Ok(current);
    }
    if req["op"] == "backupTrim" {
        let ids = trim_plan(&current, req, &list_backups_on_disk(dir, owner)?)?;
        let files = scan_backup_files(dir, owner)?;
        let mut paths = Vec::new();
        for id in &ids {
            let file = files.iter().find(|f| &f.id == id).ok_or(STALE)?;
            verified_backup(file, owner)?;
            paths.push(&file.path);
        }
        for path in paths {
            fs::remove_file(path)
                .map_err(|_| "Nettoyage interrompu. Actualisez la liste des sauvegardes.")?;
        }
        return Ok(json!({"removed":ids.len()}));
    }
    if req["op"] == "backupList" {
        return list_backups_on_disk(dir, owner);
    }
    if req["op"] == "backupCreate" {
        require_current_revision(req, &current)?;
        return create_backup_on_disk(
            dir,
            owner,
            &current,
            "manual",
            backup_limit(&current["data"]),
        );
    }
    if req["op"] == "backupRestore" {
        return restore_backup_on_disk(dir, owner, &current, req);
    }
    if req["op"] != "save" {
        return Err(STALE.into());
    }
    let next = change(&current, req)?;
    let today = today_key();
    if req["protect"] == true {
        create_backup_on_disk(
            dir,
            owner,
            &current,
            "safety",
            backup_limit(&current["data"]),
        )?;
    } else if maintenance
        && should_auto_backup(&current, &req["data"], None, &today)
        && !has_recent_backup(dir, owner, &req["data"], &today)?
    {
        create_backup_on_disk(dir, owner, &current, "auto", backup_limit(&req["data"]))?;
    }
    let sealed = encode(&next, owner, crate::native::seal_directory)?;
    crate::profile::atomic_write(&path, sealed.as_bytes())?;
    if fs::read_to_string(&path).map_err(|_| INVALID)? != sealed {
        return Err(INVALID.into());
    }
    Ok(next)
}

impl Directory {
    #[cfg(test)]
    pub(crate) fn desk(&mut self, req: &Value) -> Data {
        self.desk_with_policy(req, true)
    }
    pub(crate) fn desk_with_policy(&mut self, req: &Value, maintenance: bool) -> Data {
        if !maintenance && req["protect"] == true {
            return Err("La protection de la purge nécessite l’entretien local.".into());
        }
        if !maintenance
            && matches!(
                req["op"].as_str(),
                Some("backupCreate" | "backupList" | "backupRestore" | "backupTrim")
            )
        {
            return Err("Entretien désactivé dans la configuration.".into());
        }
        self.expire();
        let owner = self.journal_owner()?;
        #[cfg(any(test, not(windows)))]
        {
            LOCAL.with(|cell| {
                let mut map = cell.borrow_mut();
                let state = map.entry(owner).or_insert_with(LocalState::new);
                let current = state.document.clone();
                if req["op"] == "load" {
                    if maintenance
                        && req["catchUp"] == true
                        && should_auto_backup(
                            &current,
                            &current["data"],
                            state.last_backup.as_deref(),
                            &today_key(),
                        )
                    {
                        create_local_backup(state, "auto", backup_limit(&current["data"]))?;
                    }
                    Ok(current)
                } else if req["op"] == "backupTrim" {
                    let ids = trim_plan(&current, req, &local_backup_list(state))?;
                    state.backups.retain(|b| !ids.contains(&b.id));
                    Ok(json!({"removed":ids.len()}))
                } else if req["op"] == "backupList" {
                    Ok(local_backup_list(state))
                } else if req["op"] == "backupCreate" {
                    require_current_revision(req, &current)?;
                    create_local_backup(state, "manual", backup_limit(&current["data"]))
                } else if req["op"] == "backupRestore" {
                    restore_local_backup(state, req)
                } else if req["op"] != "save" {
                    Err(STALE.into())
                } else {
                    let next = change(&current, req)?;
                    if req["protect"] == true {
                        create_local_backup(state, "safety", backup_limit(&current["data"]))?;
                    } else if maintenance
                        && should_auto_backup(
                            &current,
                            &req["data"],
                            state.last_backup.as_deref(),
                            &today_key(),
                        )
                    {
                        create_local_backup(state, "auto", backup_limit(&req["data"]))?;
                    }
                    state.document = next.clone();
                    Ok(next)
                }
            })
        }
        #[cfg(all(windows, not(test)))]
        {
            let _guard = system::lock("Desk")?;
            desk_on_disk(&crate::profile::config()?, &owner, req, maintenance)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(s: &str) -> Result<String> {
        Ok(s.into())
    }
    #[test]
    fn protected_segments_reject_wrong_owner_mixing_loss_and_reordering() {
        let item = json!({"name":"é".repeat(90_000)});
        let encoded = encode(&item, "one", plain).unwrap();
        let second = encode(&item, "one", plain).unwrap();
        assert_eq!(decode(&encoded, "one", plain).unwrap(), item);
        assert!(decode(&encoded, "two", plain).is_err());
        let mut parts: Vec<_> = encoded.lines().collect();
        assert!(decode(parts[0], "one", plain).is_err());
        parts.swap(0, 1);
        assert!(decode(&parts.join("\n"), "one", plain).is_err());
        parts.swap(0, 1);
        parts[1] = second.lines().nth(1).unwrap();
        assert!(decode(&parts.join("\n"), "one", plain).is_err());
    }
    #[test]
    fn local_document_requires_current_revision() {
        let req = json!({"op":"save","expected":0,"data":{"list":[] }});
        let n = change(&empty(), &req).unwrap();
        assert!(change(&n, &req).is_err());
        assert!(change(&n, &json!({"op":"save","expected":1,"data":[]})).is_err());
    }
    #[test]
    fn backup_policy_is_opt_in_and_history_is_bounded() {
        assert!(!backup_enabled(&json!({"list": []})));
        assert_eq!(backup_limit(&json!({"list": []})), MAX_BACKUPS);
        assert!(backup_enabled(
            &json!({"backup": {"enabled": true, "max": 999}})
        ));
        assert_eq!(
            backup_limit(&json!({"backup": {"enabled": true, "max": 999}})),
            MAX_BACKUPS
        );
        assert_eq!(
            backup_limit(&json!({"backup": {"enabled": true, "max": 2}})),
            2
        );
        assert!(!backup_enabled(&json!({"backup": {"enabled": false}})));
    }
    #[test]
    fn backup_file_name_round_trips_only_for_the_same_owner() {
        let id = "0123456789abcdef0123456789abcdef";
        let name = backup_file_name("owner", "2026-12-30", "05:56:37", id);
        let parsed = parse_backup_name(&name, "owner").unwrap();
        assert_eq!(parsed.id, id);
        assert_eq!(parsed.date, "2026-12-30");
        assert_eq!(parsed.time, "05:56:37");
        assert!(parse_backup_name(&name, "other").is_none());
        assert!(parse_backup_name(
            &backup_file_name(
                "owner",
                "2026-12-30",
                "05:56:37",
                "0123456789ABCDEF0123456789ABCDEF"
            ),
            "owner"
        )
        .is_none());
    }
    #[test]
    fn disk_history_handles_a_new_profile_and_protects_the_latest_copy() {
        let dir = std::env::temp_dir().join(format!("waptext-test-{}", new_backup_id().unwrap()));
        assert!(scan_backup_files(&dir, "test").unwrap().is_empty());
        std::fs::create_dir(&dir).unwrap();
        let latest = "0".repeat(32);
        for id in ["f".repeat(32), latest.clone()] {
            let path = dir.join(backup_file_name("test", "2026-01-03", "19:00:00", &id));
            std::fs::write(path, []).unwrap();
        }
        assert!(scan_backup_files(&dir, "other").unwrap().is_empty());
        prune_backups_on_disk(&scan_backup_files(&dir, "test").unwrap(), 1, &latest).unwrap();
        let kept = scan_backup_files(&dir, "test").unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, latest);
        std::fs::remove_file(&kept[0].path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn windows_encrypted_desk_roundtrip_in_isolated_profile() {
        let root = std::env::temp_dir().join(format!("waptext-test-{}", new_backup_id().unwrap()));
        std::fs::create_dir(&root).unwrap();
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _owned = Temp(root.clone());
        let config = root.join("Profil").join("waptconsole.ini");
        let run = |req: Value| desk_on_disk(&config, "test", &req, true);
        assert_eq!(run(json!({"op":"backupList"})).unwrap(), json!([]));
        assert_eq!(run(json!({"op":"load"})).unwrap(), empty());
        assert!(!config.parent().unwrap().exists());
        run(json!({"op":"save","expected":0,"data":{"list":[1],"backup":true}})).unwrap();
        assert!(!config.exists());
        std::fs::write(&config, b"unchanged").unwrap();
        run(json!({"op":"save","expected":1,"data":{"list":[2],"backup":true}})).unwrap();
        let copies = run(json!({"op":"backupList"})).unwrap();
        assert_eq!(copies[0]["kind"], "auto");
        let manual = run(json!({"op":"backupCreate","expected":2})).unwrap();
        assert_eq!(manual["kind"], "manual");
        assert!(run(json!({"op":"backupRestore","expected":1,"backup":copies[0]["id"]})).is_err());
        let restored =
            run(json!({"op":"backupRestore","expected":2,"backup":copies[0]["id"]})).unwrap();
        assert_eq!(restored["data"]["list"], json!([1]));
        assert_eq!(restored["revision"], 3);
        assert_eq!(run(json!({"op":"load"})).unwrap(), restored);
        let history = run(json!({"op":"backupList"})).unwrap();
        assert!(history
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["kind"] == "safety" && entry["revision"] == 2));
        assert_eq!(
            desk_on_disk(&config, "other", &json!({"op":"backupList"}), true).unwrap(),
            json!([])
        );
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "unchanged");
    }

    #[cfg(windows)]
    #[test]
    fn unreadable_windows_backup_cannot_suppress_catch_up_or_displace_last_good_copy() {
        let root = std::env::temp_dir().join(format!("waptext-test-{}", new_backup_id().unwrap()));
        std::fs::create_dir(&root).unwrap();
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _owned = Temp(root.clone());
        let config = root.join("waptconsole.ini");
        let run = |request: Value| desk_on_disk(&config, "test", &request, true);
        let document = run(
            json!({"op":"save","expected":0,"data":{"backup":{"enabled":true,"days":7,"max":1}}}),
        )
        .unwrap();
        let (date, time) = now_date_time();
        let corrupt = root.join(backup_file_name(
            "test",
            &date,
            &time,
            &new_backup_id().unwrap(),
        ));
        std::fs::write(&corrupt, b"incomplete").unwrap();
        assert_eq!(run(json!({"op":"load","catchUp":true})).unwrap(), document);
        assert_eq!(run(json!({"op":"load","catchUp":true})).unwrap(), document);
        let entries = run(json!({"op":"backupList"})).unwrap();
        let rows = entries.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|e| e["kind"] == "auto"));
        assert!(rows.iter().any(|e| e["kind"] == "unreadable"));
        assert!(run(json!({"op":"backupTrim","expected":1,"entries":rows})).is_err());
        assert_eq!(std::fs::read(corrupt).unwrap(), b"incomplete");
    }
    #[cfg(windows)]
    #[test]
    fn rotation_on_disk_keeps_protections_and_catches_up_once() {
        let root = std::env::temp_dir().join(format!("waptext-test-{}", new_backup_id().unwrap()));
        std::fs::create_dir(&root).unwrap();
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                crate::clock::remettre();
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _owned = Temp(root.clone());
        let config = root.join("waptconsole.ini");
        let run = |request: Value| desk_on_disk(&config, "test", &request, true).unwrap();
        let kinds = || {
            let entries = run(json!({"op":"backupList"}));
            let mut kinds = entries
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["kind"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>();
            kinds.sort();
            kinds
        };
        run(json!({"op":"save","expected":0,
            "data":{"list":[1],"backup":{"enabled":true,"hours":1,"max":1}}}));
        let copy = run(json!({"op":"backupCreate","expected":1}));
        run(json!({"op":"backupRestore","expected":1,"backup":copy["id"]}));
        assert_eq!(kinds(), ["manual", "safety"]);
        // La copie suivante remplace la copie manuelle, jamais la protection.
        for _ in 0..2 {
            crate::clock::avancer(std::time::Duration::from_secs(3600));
            run(json!({"op":"load","catchUp":true}));
            assert_eq!(kinds(), ["auto", "safety"]);
        }
        // Cinq heures de retard ne donnent qu’une copie, même sans rotation.
        run(json!({"op":"save","expected":2,
            "data":{"list":[1],"backup":{"enabled":true,"hours":1,"max":8}}}));
        let before = kinds().len();
        crate::clock::avancer(std::time::Duration::from_secs(5 * 3600));
        for _ in 0..2 {
            run(json!({"op":"load","catchUp":true}));
            assert_eq!(kinds().len(), before + 1);
        }
    }
    #[test]
    fn backups_exclude_the_series_checkpoint_in_both_stores() {
        let original = json!({"revision":1,"data":{"list":[1],"remainingAccounts":{"rows":[{"account":"exemple"}]}}});
        let expected = json!({"revision":1,"data":{"list":[1]}});
        let mut state = LocalState::new();
        state.document = original.clone();
        for kind in ["manual", "auto", "safety"] {
            create_local_backup(&mut state, kind, MAX_BACKUPS).unwrap();
            assert_eq!(state.backups.last().unwrap().document, expected);
            let id = "0123456789abcdef0123456789abcdef";
            let wrapper = backup_wrapper(id, "2026-01-03", kind, &original);
            assert_eq!(wrapper["document"], expected);
            assert_eq!(validate_backup_wrapper(&wrapper, id).unwrap(), expected);
        }
        assert_eq!(state.document, original);
    }

    #[test]
    fn restore_keeps_only_the_live_checkpoint_even_with_legacy_backups() {
        let legacy = json!({"revision":1,"data":{"list":[1],"remainingAccounts":{"rows":[{"id":"a"},{"id":"b"}]}}});
        for data in [
            json!({"list":[2],"remainingAccounts":{"rows":[{"id":"b"}]}}),
            json!({"list":[2],"remainingAccounts":null}),
            json!({"list":[2]}),
        ] {
            let mut state = LocalState::new();
            state.document = legacy.clone();
            let first = create_local_backup(&mut state, "manual", MAX_BACKUPS).unwrap();
            state.backups[0].document = legacy.clone();
            state.document = json!({"revision":2,"data":data});
            let restored =
                restore_local_backup(&mut state, &json!({"expected":2,"backup":first["id"]}))
                    .unwrap();
            assert_eq!(restored["revision"], 3);
            assert_eq!(restored["data"]["list"], json!([1]));
            assert_eq!(
                restored["data"].get("remainingAccounts"),
                data.get("remainingAccounts")
            );
            let safety = state.backups.last().unwrap();
            assert_eq!(safety.kind, "safety");
            assert!(safety.document["data"].get("remainingAccounts").is_none());
            // Une deuxième restauration d’une copie filtrée préserve aussi la progression.
            let again = restored_revision(&restored, safety.document.clone()).unwrap();
            assert_eq!(again["data"], data);
        }
    }

    #[test]
    fn restore_never_drops_the_active_checkpoint_to_make_space() {
        let mut state = LocalState::new();
        state.document = json!({"revision":1,"data":{"list":"x".repeat(LIMIT-16)}});
        let first = create_local_backup(&mut state, "manual", MAX_BACKUPS).unwrap();
        let live = json!({"revision":2,"data":{"remainingAccounts":{"rows":[{"id":"b"}]}}});
        state.document = live.clone();
        assert!(
            restore_local_backup(&mut state, &json!({"expected":2,"backup":first["id"]})).is_err()
        );
        assert_eq!(state.document, live);
        assert_eq!(state.backups.len(), 1);
    }

    #[test]
    fn backup_wrapper_requires_matching_id_and_revision() {
        let document = json!({"revision": 3, "data": {"list": [1]}});
        let wrapper = backup_wrapper(
            "0123456789abcdef0123456789abcdef",
            "2026-12-30",
            "manual",
            &document,
        );
        assert_eq!(
            validate_backup_wrapper(&wrapper, "0123456789abcdef0123456789abcdef").unwrap(),
            document
        );
        assert!(validate_backup_wrapper(&wrapper, "ffffffffffffffffffffffffffffffff").is_err());
        let mut old = wrapper.clone();
        old.as_object_mut().unwrap().remove("version");
        validate_backup_wrapper(&old, "0123456789abcdef0123456789abcdef").unwrap();
        old["version"] = json!(2);
        assert!(validate_backup_wrapper(&old, "0123456789abcdef0123456789abcdef").is_err());
        let mut bad = wrapper.clone();
        bad["revision"] = json!(4);
        assert!(validate_backup_wrapper(&bad, "0123456789abcdef0123456789abcdef").is_err());
    }
    #[test]
    fn backup_cadence_uses_complete_utc_dates_and_legacy_daily_defaults() {
        let enabled = json!({"backup":{"enabled":true,"days":3}});
        assert!(covered(&enabled, "2024-02-28", "2024-03-01"));
        assert!(!covered(&enabled, "2024-02-28", "2024-03-02"));
        assert!(!covered(&enabled, "2025-02-29", "2025-03-01"));
        assert!(!covered(&enabled, "2026-01-02", "2026-01-01"));
        assert!(covered(&enabled, "2025-12-31", "2026-01-01"));
        assert!(!covered(
            &json!({"backup":true}),
            "2025-12-31",
            "2026-01-01"
        ));
    }
    #[test]
    fn hourly_backup_obeys_exact_boundary_and_pauses_when_clock_goes_back() {
        let data = json!({"backup":{"enabled":true,"hours":1}});
        assert!(defer(&data, "2024-02-29T23:59:59", "2024-03-01T00:59:58"));
        assert!(!defer(&data, "2024-02-29T23:59:59", "2024-03-01T00:59:59"));
        assert!(defer(&data, "2025-03-01T06:00:01", "2025-03-01T06:00:00"));
        assert!(!defer(
            &json!({"backup":true}),
            "2024-02-29T23:59:59",
            "2024-03-01T00:00:00"
        ));
        assert_eq!(backup_hours(&json!({"backup":{"days":30}})), 720);
    }
    #[test]
    fn idle_clock_waits_one_minute_and_defers_failures_without_replay() {
        use crate::clock::Instant;
        use std::time::Duration;
        let now = Instant::now();
        let mut clock = BackupClock::default();
        for sec in [0, 59] {
            clock.poll(now + Duration::from_secs(sec), || panic!())
        }
        let mut visits = 0;
        for sec in [60, 61, 959, 960, 1019, 1020] {
            clock.poll(now + Duration::from_secs(sec), || {
                visits += 1;
                visits != 1
            })
        }
        assert_eq!(visits, 3);
    }
    #[test]
    fn rotation_excludes_protection_copies_even_after_more_manual_backups() {
        let mut state = LocalState::new();
        state.document = json!({"revision":1,"data":{"list":[]}});
        create_local_backup(&mut state, "safety", 1).unwrap();
        create_local_backup(&mut state, "manual", 1).unwrap();
        create_local_backup(&mut state, "auto", 1).unwrap();
        assert_eq!(state.backups.len(), 2);
        assert_eq!(state.backups[0].kind, "safety");
        let entries = json!([{"kind":"auto"},{"kind":"safety"},{"kind":"manual"}]);
        assert_eq!(
            excess(entries.as_array().unwrap(), 1),
            vec![&entries[1], &entries[2]]
        );
    }
    #[test]
    fn trim_never_uses_an_unreadable_copy_or_another_profiles_receipt() {
        let current = json!({"revision":2,"data":{"backup":{"max":1}}});
        let entries = json!([{"id":"a".repeat(32),"kind":"unreadable"},{"id":"b".repeat(32),"kind":"manual"},{"id":"c".repeat(32),"kind":"safety"}]);
        let request = json!({"expected":2,"entries":entries});
        assert_eq!(
            trim_plan(&current, &request, &entries).unwrap(),
            vec!["c".repeat(32)]
        );
        let mut changed = entries.clone();
        changed[2]["id"] = json!("d".repeat(32));
        assert!(trim_plan(&current, &request, &changed).is_err());
        let mut tampered = request.clone();
        tampered["expected"] = json!(1);
        assert!(trim_plan(&current, &tampered, &entries).is_err());
    }
    #[test]
    fn automatic_backup_only_happens_on_the_first_save_of_the_day() {
        let current = json!({"revision": 1, "data": {"list": []}});
        let enabled = json!({"list": [], "backup": {"enabled": true}});
        let disabled = json!({"list": []});
        assert!(should_auto_backup(&current, &enabled, None, "2026-12-30"));
        assert!(!should_auto_backup(
            &current,
            &enabled,
            Some("2026-12-30"),
            "2026-12-30"
        ));
        assert!(!should_auto_backup(&current, &disabled, None, "2026-12-30"));
        assert!(!should_auto_backup(&empty(), &enabled, None, "2026-12-30"));
    }
    #[test]
    fn local_backup_history_keeps_only_the_newest_entries() {
        let mut state = LocalState::new();
        state.document = json!({"revision": 1, "data": {"list": []}});
        let mut ids = Vec::new();
        for _ in 0..3 {
            ids.push(
                create_local_backup(&mut state, "manual", 2).unwrap()["id"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
        }
        assert_eq!(state.backups.len(), 2);
        assert_eq!(state.backups[0].id, ids[1]);
        assert_eq!(state.backups[1].id, ids[2]);
    }
    #[test]
    fn local_restore_uses_a_safety_copy_and_expected_revision() {
        let mut state = LocalState::new();
        state.document =
            json!({"revision": 1, "data": {"list": [1], "backup": {"enabled": true, "max": 2}}});
        let first = create_local_backup(&mut state, "manual", 2).unwrap();
        state.document =
            json!({"revision": 2, "data": {"list": [2], "backup": {"enabled": true, "max": 2}}});
        let restored = restore_local_backup(
            &mut state,
            &json!({"op": "backupRestore", "expected": 2, "backup": first["id"]}),
        )
        .unwrap();
        assert_eq!(restored["revision"], json!(3));
        assert_eq!(restored["data"]["list"], json!([1]));
        assert_eq!(state.backups.len(), 2);
        assert_eq!(state.backups.last().unwrap().kind, "safety");
        assert_eq!(state.document["revision"], json!(3));
        assert!(change(
            &state.document,
            &json!({"op":"save","expected":1,"data":{}})
        )
        .is_err());
        assert!(restore_local_backup(
            &mut state,
            &json!({"op": "backupRestore", "expected": 2, "backup": first["id"]})
        )
        .is_err());
    }
}

#[cfg(all(test, windows))]
#[test]
fn protected_windows_chunks_roundtrip_without_writing_a_profile() {
    use crate::native::{seal_directory, unseal_directory};
    let owner = "test";
    let doc = json!({"name":"é".repeat(90_000),"revision":17});
    let sealed = encode(&doc, owner, seal_directory).unwrap();
    assert!(sealed.lines().count() > 1);
    assert_eq!(decode(&sealed, owner, unseal_directory).unwrap(), doc);
    assert!(decode(&sealed, "another", unseal_directory).is_err());
}
