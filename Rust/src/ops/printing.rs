//! File d’impression d’un poste. Le nom des documents n’est jamais lu ni affiché.
//! Un seul travail est retiré à la fois, après avoir été relu à l’identique.
use super::*;

const JOBS: &str =
    "SELECT JobId,Name,StatusMask,TimeSubmitted,TotalPages,PagesPrinted,Size,Owner FROM Win32_PrintJob";
const LIMIT: usize = 200;
const GONE: &str =
    "Ce travail n’est plus dans la file ou a changé. Relisez la file. Rien n’a été envoyé.";
/// Du plus gênant au plus banal : un travail en porte souvent plusieurs.
const STATES: [(u64, &str, bool); 11] = [
    (0x400, "Intervention demandée sur l’imprimante", true),
    (0x40, "Plus de papier", true),
    (0x20, "Imprimante hors ligne", true),
    (0x200, "Pilote bloqué", true),
    (0x2, "Erreur", true),
    (0x4, "Suppression en cours", true),
    (0x1, "En pause", true),
    (0x10, "Impression en cours", false),
    (0x8, "Préparation", false),
    (0x80, "Imprimé", false),
    (0x100, "Supprimé", false),
];

/// « Win32_PrintJob.Name="Imprimante, 12" » : l’imprimante et le numéro, ou rien.
fn parts(path: &str) -> Option<(String, u32)> {
    let name = instance(path, "Win32_PrintJob.Name")?;
    let (printer, id) = name.rsplit_once(", ")?;
    let id = id.parse().ok()?;
    (!printer.is_empty()).then(|| (printer.to_owned(), id))
}
pub(super) fn job_path(path: &str) -> bool {
    parts(path).is_some()
}

struct Job {
    path: String,
    printer: String,
    id: u32,
    row: Row,
}
impl Job {
    /// Un numéro est réutilisé après un redémarrage du spouleur : l’heure d’envoi le distingue.
    fn key(&self) -> Value {
        json!({"printer":self.printer,"id":self.id,"submitted":self.row.raw("TimeSubmitted")})
    }
    fn shown(&self, now: OffsetDateTime) -> Value {
        let mask = self.row.num("StatusMask");
        let state = STATES.iter().find(|(bit, ..)| mask.is_some_and(|m| m & bit != 0));
        let sent = self.row.time("TimeSubmitted");
        let minutes = sent.map(|t| (now - t).whole_minutes()).filter(|m| *m >= 0);
        // Aucune page imprimée est une réponse. Un document de zéro page n’en est pas une.
        let count = |key| self.row.num(key).filter(|n| *n > 0 || key == "PagesPrinted");
        json!({"key":self.key(),"id":self.id,"printer":safe(&self.printer),"owner":self.row.text("Owner"),
            "state":state.map_or(if mask.is_some() {"En attente"} else {"Inconnu"},|s|s.1),"stuck":state.is_some_and(|s|s.2),
            "sent":sent.map(stamp),"minutes":minutes,"pages":count("TotalPages"),"printed":count("PagesPrinted"),"size":count("Size")})
    }
}
fn jobs(c: &dyn Cim) -> Res<(Vec<Job>, usize)> {
    let rows = c.query(JOBS, LIMIT + 1)?;
    let total = rows.len();
    let list = rows
        .into_iter()
        .take(LIMIT)
        .filter_map(|row| {
            let path = row.raw("__RELPATH").to_owned();
            let (printer, id) = parts(&path)?;
            (row.num("JobId") == Some(id.into())).then_some(Job { path, printer, id, row })
        })
        .collect();
    Ok((list, total))
}

pub(super) fn read(c: &dyn Cim) -> Res<Value> {
    let spooler = c.query("SELECT State FROM Win32_Service WHERE Name='Spooler'", 1)?;
    if !spooler.first().is_some_and(|s| s.is("State", "Running")) {
        return Err("Service Impression arrêté ou absent. La file ne peut pas être lue. Relancez-le dans Services Windows.".into());
    }
    let (mut list, total) = jobs(c)?;
    list.sort_by(|a, b| {
        (a.printer.to_lowercase(), a.row.raw("TimeSubmitted"), a.id)
            .cmp(&(b.printer.to_lowercase(), b.row.raw("TimeSubmitted"), b.id))
    });
    let now = OffsetDateTime::now_utc();
    // Ce qui manque à la liste se dit : une file partielle n’est pas une file vide.
    let missing = [
        if total > LIMIT { "La file est plus longue que les 200 travaux lus.".into() } else { String::new() },
        match total.min(LIMIT) - list.len() {
            0 => String::new(),
            1 => "1 travail non identifiable, absent de la liste.".into(),
            n => format!("{n} travaux non identifiables, absents de la liste."),
        },
    ];
    let missing = missing.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let mut out = json!({"jobs":list.iter().map(|j|j.shown(now)).collect::<Vec<_>>()});
    if !missing.is_empty() {
        out["warning"] = json!(missing);
    }
    Ok(out)
}

/// Question posée avant l’envoi. La clé est relue champ par champ, puis comparée à la file.
pub(super) fn order(v: &Value, name: &str, request: &mut Value) -> Res<String> {
    let key = &v["key"];
    let (printer, sent) = (key["printer"].as_str().unwrap_or(""), key["submitted"].as_str().unwrap_or(""));
    let id = key["id"].as_u64().and_then(|n| u32::try_from(n).ok());
    let odd = |s: &str, max: usize| s.chars().count() > max || s.chars().any(char::is_control);
    let Some(id) = id.filter(|_| !printer.is_empty() && !odd(printer, 260) && !odd(sent, 25)) else {
        return Err("Travail d’impression non identifiable. Relisez la file. Rien n’a été envoyé.".into());
    };
    request["key"] = json!({"printer":printer,"id":id,"submitted":sent});
    let when = dmtf(sent).map_or(String::new(), |t| format!(" Envoyé le {}.", stamp(t)));
    Ok(format!("Supprimer le travail {id} de l’imprimante {} sur {name} ?{when} Le document sera perdu.", safe(printer)))
}

/// `key` : le travail tel que l’aperçu l’a montré.
pub(super) fn drop_job(c: &dyn Cim, key: &Value, stop: Stop<'_>, wait: Duration) -> Res<Value> {
    let find = || -> Res<Option<Job>> { Ok(jobs(c)?.0.into_iter().find(|j| j.key() == *key)) };
    let job = find()?.ok_or(GONE)?;
    let name = format!("Travail {} de {}", job.id, safe(&job.printer));
    check(stop)?;
    let code = c.invoke(Method::DropJob(&job.path))?;
    if code != 0 {
        crate::effects::refused();
        return Err(format!("Demande refusée par Windows (code {code})."));
    }
    for i in 0..6 {
        if i > 0 {
            std::thread::sleep(wait);
        }
        if find()?.is_none() {
            return Ok(json!({"message":format!("{name} retiré de la file. Le document n’est pas conservé.")}));
        }
    }
    Err(format!("{name} : demande acceptée, travail encore visible. Relancer le service Impression peut le libérer."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn job(name: &str, id: &str, mask: &str, sent: &str) -> Vec<(&'static str, String)> {
        vec![
            ("__RELPATH", format!("Win32_PrintJob.Name=\"{name}, {id}\"")),
            ("JobId", id.into()),
            ("StatusMask", mask.into()),
            ("TimeSubmitted", sent.into()),
            ("Owner", "c.martin".into()),
            ("TotalPages", "3".into()),
        ]
    }
    const AT: &str = "20261230102030.000000+060";
    struct Fake {
        jobs: RefCell<Vec<Vec<(&'static str, String)>>>,
        sent: RefCell<Vec<String>>,
        spooler: &'static str,
        /// Relectures pendant lesquelles le travail reste visible après la demande.
        linger: Cell<usize>,
    }
    fn fake(jobs: Vec<Vec<(&'static str, String)>>) -> Fake {
        Fake {
            jobs: RefCell::new(jobs),
            sent: RefCell::default(),
            spooler: "Running",
            linger: Cell::new(0),
        }
    }
    impl Cim for Fake {
        fn query(&self, q: &str, limit: usize) -> Res<Vec<Row>> {
            assert!(!q.contains("Document") && !q.contains('*'));
            if q.contains("Win32_Service") {
                return Ok(vec![row(&[("State", self.spooler)])]);
            }
            let sent = self.sent.borrow();
            let gone = !sent.is_empty() && {
                let left = self.linger.get();
                self.linger.set(left.saturating_sub(1));
                left == 0
            };
            Ok(self
                .jobs
                .borrow()
                .iter()
                .filter(|j| !gone || !sent.contains(&j[0].1))
                .take(limit)
                .map(|j| Row(j.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()))
                .collect())
        }
        fn invoke(&self, m: Method<'_>) -> Res<u32> {
            let Method::DropJob(path) = m else { panic!("demande imprévue") };
            self.sent.borrow_mut().push(path.into());
            Ok(0)
        }
    }

    #[test]
    fn la_file_se_lit_sans_nom_de_document() {
        let c = fake(vec![
            job("Accueil", "12", "18", AT),
            job("Accueil", "7", "0", "20261230102029.000000+060"),
            job(r"\\\\serveur\\Étage 2, couleur", "3", "1096", "illisible"),
            vec![("__RELPATH", "Win32_PrintJob.Name=\"Sans numéro\"".into()), ("JobId", "4".into())],
        ]);
        let out = read(&c).unwrap();
        assert_eq!(out["warning"], "1 travail non identifiable, absent de la liste.");
        let list = out["jobs"].as_array().unwrap();
        let short: Vec<_> = list.iter().map(|j| (j["id"].as_u64().unwrap(), j["state"].as_str().unwrap(), j["stuck"] == true)).collect();
        assert_eq!(short, [(3, "Intervention demandée sur l’imprimante", true), (7, "En attente", false), (12, "Erreur", true)]);
        assert_eq!(list[0]["printer"], r"\\serveur\Étage 2, couleur");
        assert!(list[0]["sent"].is_null() && list[0]["minutes"].is_null() && list[0]["size"].is_null());
        assert!(list[2]["minutes"].as_i64().unwrap() >= 0);
        // Un état que Windows ne donne pas ne se lit pas « En attente ».
        let blank = read(&fake(vec![job("A", "1", "", AT)])).unwrap();
        assert_eq!((&blank["jobs"][0]["state"], &blank["jobs"][0]["stuck"]), (&json!("Inconnu"), &json!(false)));
        assert!(blank["warning"].is_null());
        let mut c = fake((1..=201).map(|i| job("A", &i.to_string(), "0", AT)).collect());
        assert_eq!(read(&c).unwrap()["warning"], "La file est plus longue que les 200 travaux lus.");
        for i in 0..2 {
            c.jobs.borrow_mut()[i][1].1 = "0".into();
        }
        assert_eq!(read(&c).unwrap()["warning"], "La file est plus longue que les 200 travaux lus. 2 travaux non identifiables, absents de la liste.");
        // Service arrêté : la raison dit où le relancer.
        c.spooler = "Stopped";
        assert!(read(&c).unwrap_err().contains("Services Windows"));
    }
    #[test]
    fn un_seul_travail_part_apres_relecture() {
        let key = |id: u32, sent: &str| json!({"printer":"Accueil","id":id,"submitted":sent});
        let c = fake(vec![job("Accueil", "12", "2", AT), job("Accueil", "13", "0", AT)]);
        // Même numéro, autre heure : le spouleur a redémarré, ce n’est plus le même document.
        for bad in [key(12, "20261230102031.000000+060"), key(14, AT), json!({"printer":"accueil","id":12,"submitted":AT}), json!(null)] {
            assert_eq!(drop_job(&c, &bad, &|| false, Duration::ZERO).unwrap_err(), GONE);
        }
        assert_eq!(drop_job(&c, &key(12, AT), &|| true, Duration::ZERO).unwrap_err(), STOPPED);
        assert!(c.sent.borrow().is_empty());
        c.linger.set(3);
        let out = drop_job(&c, &key(12, AT), &|| false, Duration::ZERO).unwrap();
        assert!(out["message"].as_str().unwrap().contains("retiré"));
        assert_eq!(*c.sent.borrow(), [r#"Win32_PrintJob.Name="Accueil, 12""#]);
        let c = fake(vec![job("Accueil", "12", "2", AT)]);
        c.linger.set(99);
        assert!(drop_job(&c, &key(12, AT), &|| false, Duration::ZERO).unwrap_err().contains("encore visible"));
        assert_eq!(c.sent.borrow().len(), 1, "aucune seconde demande");
    }
    #[test]
    fn seul_un_travail_d_impression_peut_etre_vise() {
        assert!(job_path(r#"Win32_PrintJob.Name="Accueil, 12""#));
        assert!(job_path(r#"Win32_PrintJob.Name="\\\\srv\\A \"1\", B, 12""#));
        for bad in [
            r#"Win32_Process.Handle="12""#, r#"Win32_PrintJob.Name="Accueil""#, r#"Win32_PrintJob.Name=", 12""#, r#"Win32_PrintJob.Name="A, x""#,
            r#"Win32_PrintJob.Name="A, 1" OR "B, 2""#, r#"\\autre\root\cimv2:Win32_PrintJob.Name="A, 1""#, "Win32_PrintJob", "",
        ] {
            assert!(!job_path(bad), "{bad}");
        }
    }
}
