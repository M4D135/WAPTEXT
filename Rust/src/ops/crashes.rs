//! Arrêts brutaux, correctifs et applications plantées ou bloquées depuis sept jours. Seuls le nom du
//! programme, sa version, le module en cause et le numéro d’un correctif sont gardés : ni message, ni
//! chemin, ni nom de personne.
use super::{diagnostic::{journal, known_event, Source, APP, SYSTEM, UPDATE}, *};

const DAYS: i64 = 7;
const MAX: usize = 500;

/// Un nom de fichier exécutable, et rien d’autre.
fn file(raw: &str) -> Option<String> {
    let name = raw.trim();
    let plain = |c: char| c.is_alphanumeric() || " ._-+()&'".contains(c);
    let known = [".exe", ".dll", ".sys", ".scr", ".ocx", ".cpl", ".drv", ".ax", ".node", ".com"].iter().any(|e| name.to_lowercase().ends_with(e));
    (known && (5..=100).contains(&name.len()) && name.chars().all(plain)).then(|| name.to_owned())
}
fn version(raw: &str) -> String {
    let v = raw.trim();
    if v.len() <= 40 && !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.') { v.to_owned() } else { String::new() }
}
/// « KB5012345 », cherché dans le titre d’un correctif. Le reste du titre n’est pas gardé.
fn article(text: &str) -> String {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let found = text.match_indices("KB").map(|(i, _)| &text[i + 2..]).find(|s| (6..=8).contains(&digits(s)));
    found.map_or(String::new(), |s| format!("KB{}", &s[..digits(s)]))
}
/// Arrêts et correctifs du journal Système, un par ligne.
fn system(c: &dyn Cim, start: OffsetDateTime) -> Res<(Vec<Value>, bool)> {
    let sources: Vec<Source> = SYSTEM.iter().chain(UPDATE).copied().collect();
    let list = c.query(&journal("System", ",InsertionStrings", start, &sources), MAX + 1)?;
    let rows = list.iter().take(MAX).filter_map(|r| {
        let (at, (source, code, _)) = known_event(r, &sources).filter(|(t, _)| *t >= start - time::Duration::HOUR)?;
        let label = if matches!(code, 19 | 20) { article(r.raw("InsertionStrings")) } else { String::new() };
        Some(json!({"at":at.unix_timestamp() * 1000,"code":code,"source":source,"label":label}))
    });
    Ok((rows.collect(), list.len() > MAX))
}
pub(super) fn read(c: &dyn Cim) -> Res<Value> {
    let start = OffsetDateTime::now_utc() - time::Duration::days(DAYS);
    let mut list = c.query(&journal("Application", ",InsertionStrings", start, APP), MAX + 1)?;
    let mut over = list.len() > MAX;
    list.truncate(MAX);
    // Un journal refusé reste « non lu ». Il ne vaut pas une semaine sans arrêt brutal.
    let (events, refused) = match system(c, start) {
        Ok((rows, more)) => {
            over |= more;
            (json!(rows), String::new())
        }
        Err(e) => (Value::Null, format!("Journal Système non lu. {e} ")),
    };
    // Programme et nature : nombre, dernière heure, puis version et module de l’événement le plus récent.
    let mut apps = BTreeMap::<(String, &str), (u32, OffsetDateTime, String, String, String)>::new();
    let mut total = 0;
    for r in &list {
        let Some((t, (_, code, _))) = known_event(r, APP).filter(|(t, _)| *t >= start - time::Duration::HOUR) else { continue };
        let kind = if code == 1000 { "crash" } else { "hang" };
        let parts: Vec<_> = r.raw("InsertionStrings").split(", ").collect();
        let part = |i: usize| parts.get(i).copied().unwrap_or("");
        let name = file(part(0)).unwrap_or_else(|| "Programme non nommé".into());
        let module = if kind == "crash" { file(part(3)).unwrap_or_default() } else { String::new() };
        total += 1;
        let item = apps.entry((name.to_lowercase(), kind)).or_insert_with(|| (0, t, name.clone(), version(part(1)), module.clone()));
        item.0 += 1;
        if t > item.1 {
            (item.1, item.2, item.3, item.4) = (t, name, version(part(1)), module);
        }
    }
    let mut rows: Vec<_> = apps
        .into_iter()
        .map(|((_, kind), (count, last, name, version, module))| json!({"name":name,"kind":kind,"count":count,"last":last.unix_timestamp() * 1000,"version":version,"module":module}))
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r["count"].as_u64(), r["last"].as_i64())));
    let limit = if over { format!("Lecture limitée à {MAX} événements par journal. Des lignes peuvent manquer.") } else { String::new() };
    Ok(json!({"days":DAYS,"total":total,"rows":rows,"events":events,"warning":format!("{refused}{limit}").trim()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plantages d’applications, puis journal Système ou son refus.
    struct Fake(Vec<Row>, Res<Vec<Row>>);
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            assert!(!q.contains("Message") && !q.contains('*'));
            let rows = if q.contains("Logfile='System'") { self.1.as_ref().map_err(Clone::clone)? } else { &self.0 };
            assert!(q.contains("Logfile='System'") || q.contains("Logfile='Application'"));
            Ok(rows.iter().take(limit).map(|r| Row(r.0.clone())).collect())
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture seule")
        }
    }
    fn line(hours: i64, source: &str, code: &str, strings: &str) -> Row {
        let t = OffsetDateTime::now_utc() - time::Duration::hours(hours);
        let at = format!("{:04}{:02}{:02}{:02}{:02}{:02}.000000+000", t.year(), t.month() as u8, t.day(), t.hour(), t.minute(), t.second());
        row(&[("TimeGenerated", &at), ("SourceName", source), ("EventCode", code), ("InsertionStrings", strings)])
    }
    fn event(hours: i64, hang: bool, strings: &str) -> Row {
        if hang { line(hours, "Application Hang", "1002", strings) } else { line(hours, "Application Error", "1000", strings) }
    }
    #[test]
    fn les_plantages_se_regroupent_par_programme() {
        let c = Fake(vec![
            event(30, false, "outil.exe, 1.2.0.0, 5f5e1000, module.dll, 1.0.0.0, 5f5e1000, c0000005, 0001, 1a2b, 01d, C:\\Users\\a.martin\\outil.exe"),
            event(2, false, "Outil.exe, 1.3.0.0, 5f5e1000, ntdll.dll, 10.0"),
            event(5, true, "outil.exe, 1.3.0.0, 1a2b"),
            event(1, false, "C:\\Users\\a.martin\\x.exe, 1.0"),
            event(1, false, ""),
            event(300, false, "ancien.exe, 1.0, , x.dll"),
        ], Ok(vec![]));
        let v = read(&c).unwrap();
        assert_eq!(v["total"], 5);
        let line = |i: usize| { let r = &v["rows"][i]; (r["name"].as_str().unwrap(), r["kind"].as_str().unwrap(), r["count"].as_u64().unwrap(), r["version"].as_str().unwrap(), r["module"].as_str().unwrap()) };
        // La version et le module viennent du dernier plantage, pas du premier.
        assert_eq!((line(0), line(1), line(2)), (("Programme non nommé", "crash", 2, "1.0", ""), ("Outil.exe", "crash", 2, "1.3.0.0", "ntdll.dll"), ("outil.exe", "hang", 1, "1.3.0.0", "")));
        assert!(!v.to_string().contains("martin"));
        assert_eq!(v["rows"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn une_lecture_limitee_se_dit() {
        let v = read(&Fake((0..501).map(|_| event(1, false, "a.exe, 1.0")).collect(), Ok(vec![]))).unwrap();
        assert_eq!((v["total"].clone(), v["warning"].as_str().unwrap().contains("500")), (json!(500), true));
        assert_eq!(read(&Fake(vec![], Ok(vec![]))).unwrap(), json!({"days":7,"total":0,"rows":[],"events":[],"warning":""}));
    }
    #[test]
    fn les_arrets_et_les_correctifs_se_datent_sans_nommer_personne() {
        let v = read(&Fake(vec![], Ok(vec![
            line(3, "Microsoft-Windows-Kernel-Power", "41", "0, 0x0"),
            line(4, "User32", "1074", r"C:\Windows\explorer.exe (PC-01), PC-01, EXEMPLE\a.martin"),
            line(5, "Microsoft-Windows-WindowsUpdateClient", "19", "Mise à jour cumulative (KB5099999), 1a2b, 200"),
            line(6, "Microsoft-Windows-WindowsUpdateClient", "20", "0x80070643, Outil KBX de KB12, 1"),
            // Même numéro, autre programme : la ligne ne vaut pas un arrêt brutal.
            line(7, "Autre", "41", ""),
            line(300, "EventLog", "6008", ""),
        ]))).unwrap();
        let rows: Vec<_> = v["events"].as_array().unwrap().iter().map(|r| (r["code"].as_u64().unwrap(), r["label"].as_str().unwrap())).collect();
        assert_eq!(rows, [(41, ""), (1074, ""), (19, "KB5099999"), (20, "")]);
        assert!(!v.to_string().contains("martin") && !v.to_string().contains("explorer"));
        // Un refus n’est pas une liste vide.
        let v = read(&Fake(vec![], Err("Accès refusé.".into()))).unwrap();
        assert!(v["events"].is_null() && v["warning"] == "Journal Système non lu. Accès refusé.");
    }
}
