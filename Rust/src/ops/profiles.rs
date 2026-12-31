//! Profils Windows d’un poste, en lecture seule. Aucune suppression n’existe ici :
//! effacer un profil emporte les fichiers de la personne.
use super::*;

const OLD: i64 = 90;
const MAX: usize = 300;

/// Dernier dossier du chemin : « C:\Users\a.martin » donne « a.martin ».
fn folder(path: &str) -> String {
    safe(path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(""))
}
pub(super) fn read(c: &dyn Cim) -> Res<Value> {
    let mut list = c.query("SELECT LocalPath,Loaded,Status,LastUseTime FROM Win32_UserProfile WHERE Special=FALSE", MAX + 1)?;
    let over = list.len() > MAX;
    list.truncate(MAX);
    let now = OffsetDateTime::now_utc();
    let mut rows: Vec<_> = list
        .iter()
        .map(|r| {
            let (used, loaded) = (r.time("LastUseTime").filter(|t| *t <= now + time::Duration::DAY), r.yes("Loaded"));
            let status = r.num("Status").unwrap_or(0);
            let days = used.map(|t| (now - t).whole_days().max(0));
            json!({"name":folder(r.raw("LocalPath")),"loaded":loaded,"temporary":status & 1 != 0,"damaged":status & 8 != 0,
                "used":used.map(|t| t.unix_timestamp() * 1000),"days":days,"old":!loaded && days.is_some_and(|d| d >= OLD)})
        })
        .collect();
    // Les plus anciens d’abord. Une date absente reste à la fin : elle ne prouve pas l’ancienneté.
    rows.sort_by_key(|r| (r["used"].is_null(), r["used"].as_i64(), r["name"].as_str().unwrap_or("").to_lowercase()));
    let count = |key: &str| rows.iter().filter(|r| r[key] == true).count();
    Ok(json!({"total":rows.len(),"loaded":count("loaded"),"temporary":count("temporary"),"damaged":count("damaged"),"old":count("old"),"limit":OLD,
        "warning":if over {format!("Liste limitée à {MAX} profils.")} else {String::new()},"rows":rows}))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(Vec<Row>);
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            assert!(q.contains("Win32_UserProfile") && q.contains("Special=FALSE"));
            Ok(self.0.iter().take(limit).map(|r| Row(r.0.clone())).collect())
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture seule")
        }
    }
    fn profile(path: &str, days: Option<i64>, loaded: &str, status: &str) -> Row {
        let t = days.map(|d| OffsetDateTime::now_utc() - time::Duration::days(d));
        let used = t.map(|t| format!("{:04}{:02}{:02}{:02}{:02}{:02}.000000+000", t.year(), t.month() as u8, t.day(), t.hour(), t.minute(), t.second())).unwrap_or_default();
        row(&[("LocalPath", path), ("Loaded", loaded), ("Status", status), ("LastUseTime", &used)])
    }
    #[test]
    fn les_plus_anciens_d_abord_et_les_dates_absentes_a_la_fin() {
        let c = Fake(vec![
            profile(r"C:\Users\recent", Some(2), "true", "0"),
            profile(r"C:\Users\sans-date", None, "false", "0"),
            profile(r"C:\Users\ancien\", Some(400), "false", "0"),
            profile(r"C:\Users\TEMP", Some(1), "false", "1"),
            profile(r"C:\Users\charge", Some(200), "true", "8"),
        ]);
        let v = read(&c).unwrap();
        let names: Vec<_> = v["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["ancien", "charge", "recent", "TEMP", "sans-date"]);
        // Un profil chargé est utilisé en ce moment, même si sa date est vieille.
        assert_eq!((v["old"].clone(), v["loaded"].clone(), v["temporary"].clone(), v["damaged"].clone(), v["total"].clone()), (json!(1), json!(2), json!(1), json!(1), json!(5)));
        assert_eq!((v["rows"][0]["days"].clone(), v["rows"][4]["days"].clone(), v["warning"].clone()), (json!(400), json!(null), json!("")));
        // Une date dans le futur vient d’une horloge fausse.
        assert!(read(&Fake(vec![profile("C:\\Users\\x", Some(-10), "false", "0")])).unwrap()["rows"][0]["used"].is_null());
    }
    #[test]
    fn une_longue_liste_est_annoncee_incomplete() {
        let v = read(&Fake((0..305).map(|i| profile(&format!(r"C:\Users\u{i}"), Some(i), "false", "0")).collect())).unwrap();
        assert_eq!((v["total"].clone(), v["warning"].clone()), (json!(300), json!("Liste limitée à 300 profils.")));
    }
}
