//! Applications plantées ou bloquées depuis sept jours. Seuls le nom du programme, sa version et le
//! module en cause sont gardés : ni message, ni chemin, ni nom de personne.
use super::*;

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
pub(super) fn read(c: &dyn Cim) -> Res<Value> {
    let now = OffsetDateTime::now_utc();
    let start = now - time::Duration::days(DAYS);
    let when = format!("{:04}{:02}{:02}{:02}{:02}{:02}.000000+000", start.year(), start.month() as u8, start.day(), start.hour(), start.minute(), start.second());
    let mut list = c.query(
        &format!("SELECT TimeGenerated,EventCode,SourceName,InsertionStrings FROM Win32_NTLogEvent WHERE Logfile='Application' AND TimeGenerated >= '{when}' AND ((SourceName='Application Error' AND EventCode=1000) OR (SourceName='Application Hang' AND EventCode=1002))"),
        MAX + 1,
    )?;
    let over = list.len() > MAX;
    list.truncate(MAX);
    // Programme et nature : nombre, dernière heure, puis version et module de l’événement le plus récent.
    let mut apps = BTreeMap::<(String, &str), (u32, OffsetDateTime, String, String, String)>::new();
    let mut total = 0;
    for r in &list {
        let Some(t) = r.time("TimeGenerated").filter(|t| *t >= start - time::Duration::HOUR) else { continue };
        let kind = match (r.raw("SourceName"), r.num("EventCode")) {
            ("Application Error", Some(1000)) => "crash",
            ("Application Hang", Some(1002)) => "hang",
            _ => continue,
        };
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
    Ok(json!({"days":DAYS,"total":total,"rows":rows,"warning":if over {format!("Lecture limitée à {MAX} événements. Des plantages peuvent manquer.")} else {String::new()}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(Vec<Row>);
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            assert!(q.contains("Logfile='Application'") && !q.contains("Message"));
            Ok(self.0.iter().take(limit).map(|r| Row(r.0.clone())).collect())
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture seule")
        }
    }
    fn event(hours: i64, hang: bool, strings: &str) -> Row {
        let t = OffsetDateTime::now_utc() - time::Duration::hours(hours);
        let at = format!("{:04}{:02}{:02}{:02}{:02}{:02}.000000+000", t.year(), t.month() as u8, t.day(), t.hour(), t.minute(), t.second());
        let (source, code) = if hang { ("Application Hang", "1002") } else { ("Application Error", "1000") };
        row(&[("TimeGenerated", &at), ("SourceName", source), ("EventCode", code), ("InsertionStrings", strings)])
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
        ]);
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
        let v = read(&Fake((0..501).map(|_| event(1, false, "a.exe, 1.0")).collect())).unwrap();
        assert_eq!((v["total"].clone(), v["warning"].as_str().unwrap().contains("500")), (json!(500), true));
        assert_eq!(read(&Fake(vec![])).unwrap(), json!({"days":7,"total":0,"rows":[],"warning":""}));
    }
}
