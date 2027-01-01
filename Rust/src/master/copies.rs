//! Copies datées du fichier maître, dans le même dossier. Seuls les noms de ce modèle
//! exact sont listés ou retirés. Un autre fichier du dossier n’est jamais touché.
use super::write::{publish, Temporary};
use super::{candidate, Result, Value, CAP, JSON};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Seek},
    path::Path,
};

const KEPT: usize = 10;
/// Les plus récentes restent toujours. Ensuite, la première de chaque jour passe avant les autres.
const RECENT: usize = 5;
const FAILED: &str = "Copie de sécurité impossible";

#[cfg(test)]
thread_local! { pub(super) static FAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

pub(crate) struct Copy {
    pub(crate) name: String,
    pub(crate) date: String,
    pub(crate) size: u64,
    pub(crate) value: std::result::Result<Value, &'static str>,
}
/// « WAPTEXT-Master-AAAAMMJJ-HHMMSS.json », avec un numéro si deux copies tombent
/// dans la même seconde.
fn dated(name: &str) -> Option<String> {
    let body = name.strip_prefix("WAPTEXT-Master-")?.strip_suffix(".json")?;
    let b = body.as_bytes();
    let digits = |s: &[u8]| s.iter().all(u8::is_ascii_digit);
    if !body.is_ascii() || !matches!(b.len(), 15 | 18) || b[8] != b'-' || !digits(&b[..8]) || !digits(&b[9..15]) {
        return None;
    }
    if b.len() == 18 && (b[15] != b'-' || !digits(&b[16..]) || &b[16..] < b"02".as_slice()) {
        return None;
    }
    let part = |i: usize, j: usize| body[i..j].parse::<u8>().unwrap_or(99);
    let ok = (1..=12).contains(&part(4, 6)) && (1..=31).contains(&part(6, 8))
        && part(9, 11) < 24 && part(11, 13) < 60 && part(13, 15) < 60;
    ok.then(|| format!("{}/{}/{} {}:{}:{}", &body[6..8], &body[4..6], &body[..4], &body[9..11], &body[11..13], &body[13..15]))
}
/// Noms du plus récent au plus ancien.
fn names(dir: &Path) -> Result<Vec<String>> {
    let mut list = fs::read_dir(dir)
        .map_err(|_| "Dossier des copies illisible.")?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| dated(n).is_some())
        .collect::<Vec<_>>();
    // Sans l’extension, « …-02 » se range après la première copie de la même seconde.
    list.sort_by(|a, b| b.trim_end_matches(".json").cmp(a.trim_end_matches(".json")));
    Ok(list)
}
pub(super) fn list(dir: &Path) -> Result<Vec<Copy>> {
    Ok(names(dir)?
        .into_iter()
        .filter_map(|name| {
            let path = dir.join(&name);
            let size = path.symlink_metadata().ok()?.len();
            let value = candidate(&path, JSON).and_then(|v| v.ok_or("Fichier absent."));
            Some(Copy { date: dated(&name)?, name, size, value })
        })
        .collect())
}
/// Copie exacte du fichier ouvert. Une copie déjà identique suffit.
pub(super) fn keep(dir: &Path, file: &mut fs::File) -> Result<()> {
    #[cfg(test)]
    if FAIL.get() {
        return Err(FAILED);
    }
    let mut bytes = Vec::new();
    file.rewind()
        .and_then(|_| file.take((CAP + 1) as u64).read_to_end(&mut bytes))
        .map_err(|_| FAILED)?;
    let old = names(dir)?;
    if old.first().is_some_and(|n| {
        dir.join(n).symlink_metadata().is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
            && fs::read(dir.join(n)).is_ok_and(|b| b == bytes)
    }) {
        return Ok(());
    }
    let t = crate::ops::local_time(time::OffsetDateTime::now_utc());
    let base = format!(
        "WAPTEXT-Master-{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year(), t.month() as u8, t.day(), t.hour(), t.minute(), t.second()
    );
    let temp = Temporary::prepare(dir, &bytes).map_err(|_| FAILED)?;
    // Le nom final n’est jamais écrasé. Dans la même seconde, le numéro suivant est pris.
    let made = (1..100).any(|n| {
        let name = if n == 1 { format!("{base}.json") } else { format!("{base}-{n:02}.json") };
        publish(&temp.path, &dir.join(name), false, temp.id).is_ok()
    });
    drop(temp);
    if !made {
        return Err(FAILED);
    }
    for name in surplus(&names(dir)?) {
        let path = dir.join(name);
        if path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}
/// Copies à retirer au-delà de la limite. `names` va de la plus récente à la plus ancienne.
fn surplus(names: &[String]) -> Vec<&String> {
    let over = names.len().saturating_sub(KEPT);
    let old = names.iter().skip(RECENT).collect::<Vec<_>>();
    let day = |n: &str| n[15..23].to_owned();
    let mut firsts = BTreeSet::new();
    let mut days = BTreeSet::new();
    for n in names.iter().rev() {
        if days.insert(day(n)) {
            firsts.insert(n);
        }
    }
    let (starts, others): (Vec<_>, Vec<_>) = old.into_iter().rev().partition(|n| firsts.contains(n));
    others.into_iter().chain(starts).take(over).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seul_le_nom_exact_est_une_copie() {
        assert_eq!(dated("WAPTEXT-Master-20261231-235959.json").unwrap(), "31/12/2026 23:59:59");
        assert!(dated("WAPTEXT-Master-20270101-000000-02.json").is_some());
        for bad in [JSON, "WAPTEXT-Master-20261231.json", "WAPTEXT-Master-20261231-235959.json.bak", "WAPTEXT-Master-20261331-235959.json",
            "WAPTEXT-Master-20261231-245959.json", "WAPTEXT-Master-20261231-235959-01.json", "WAPTEXT-Master-20261231-235959-2.json",
            "WAPTEXT-Master-ancien.json", "waptext-master-20261231-235959.json", "WAPTEXT-Master-2026123é-23595.json"] {
            assert!(dated(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn les_recentes_puis_la_premiere_de_chaque_jour_restent() {
        let name = |d: u32, h: u32| format!("WAPTEXT-Master-202612{d:02}-{h:02}0000.json");
        // Trois jours à une copie, puis dix copies le même jour.
        let mut all = vec![name(1, 8), name(2, 8), name(3, 8)];
        all.extend((8..18).map(|h| name(4, h)));
        all.reverse();
        let gone = surplus(&all);
        assert_eq!(gone, [&name(4, 9), &name(4, 10), &name(4, 11)]);
        let days = (1..=12).rev().map(|d| name(d, 8)).collect::<Vec<_>>();
        assert_eq!(surplus(&days), [&name(1, 8), &name(2, 8)]);
        assert!(surplus(&days[..10]).is_empty());
    }
}
