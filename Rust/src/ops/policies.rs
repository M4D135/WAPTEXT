//! Stratégies d’ordinateur réellement traitées par un poste, lues dans son journal RSoP.
//! La demande d’actualisation est une commande fixe, sans /force.
use super::*;

const LIMIT: usize = 200;
/// « cn={31B2F340-…},cn=policies,… » : l’identifiant de la stratégie, en minuscules.
fn guid(text: &str) -> Option<String> {
    let (_, rest) = text.split_once('{')?;
    let (id, _) = rest.split_once('}')?;
    let groups: Vec<_> = id.split('-').map(str::len).collect();
    (groups == [8, 4, 4, 4, 12] && id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()))
        .then(|| id.to_ascii_lowercase())
}
fn local(row: &Row) -> bool {
    guid(row.raw("id")).is_none() && guid(row.raw("guidName")).is_none()
}

struct Processed {
    at: Option<OffsetDateTime>,
    errors: Vec<Value>,
}
fn processed(c: &dyn Cim) -> Res<Processed> {
    let rows = c.query_in(
        Space::Policies,
        "SELECT displayName,endTime,error FROM RSOP_ExtensionStatus",
        64,
    )?;
    Ok(Processed {
        at: rows.iter().filter_map(|r| r.time("endTime")).max(),
        errors: rows
            .iter()
            .filter_map(|r| {
                let code = r.num("error").filter(|n| *n != 0)?;
                Some(json!({"name":r.text("displayName"),"code":code}))
            })
            .collect(),
    })
}

pub(super) fn read(c: &dyn Cim, stop: Stop<'_>) -> Res<Value> {
    let done = processed(c)?;
    check(stop)?;
    let list = c.query_in(
        Space::Policies,
        "SELECT id,name,guidName,enabled,accessDenied,filterAllowed,version FROM RSOP_GPO",
        LIMIT + 1,
    )?;
    check(stop)?;
    let links = c.query_in(
        Space::Policies,
        "SELECT GPO,appliedOrder,enabled,noOverride FROM RSOP_GPLink",
        LIMIT * 4,
    )?;
    let mut applied = Vec::new();
    let mut skipped = Vec::new();
    for gpo in list.iter().take(LIMIT) {
        let id = guid(gpo.raw("id")).or_else(|| guid(gpo.raw("guidName")));
        let own: Vec<_> = links
            .iter()
            .filter(|l| match &id {
                Some(id) => guid(l.raw("GPO")).as_ref() == Some(id),
                None => guid(l.raw("GPO")).is_none(),
            })
            .collect();
        // 0 : la stratégie est liée mais n’a pas été appliquée.
        let order = own.iter().filter_map(|l| l.num("appliedOrder")).filter(|n| *n > 0).min();
        let name = if local(gpo) { "Stratégie locale du poste".into() } else { gpo.text("name") };
        let mut entry = json!({"guid":id,"name":name});
        if let Some(order) = order {
            entry["order"] = json!(order);
            entry["enforced"] = json!(own.iter().any(|l| l.num("appliedOrder") == Some(order) && l.yes("noOverride")));
            applied.push((order, entry));
            continue;
        }
        entry["why"] = json!(if gpo.yes("accessDenied") {
            "Refusée par les autorisations de la stratégie"
        } else if gpo.is("filterAllowed", "false") {
            "Écartée par le filtre WMI"
        } else if gpo.is("enabled", "false") {
            "Partie ordinateur désactivée"
        } else if gpo.num("version") == Some(0) {
            "Aucun réglage pour l’ordinateur"
        } else if !own.is_empty() && own.iter().all(|l| l.is("enabled", "false")) {
            "Lien désactivé"
        } else {
            "Raison non fournie"
        });
        skipped.push(entry);
    }
    applied.sort_by_key(|(order, _)| *order);
    let mut out = json!({"processed":done.at.map(stamp),"errors":done.errors,"truncated":list.len()>LIMIT});
    if done.at.is_none() && applied.is_empty() && skipped.is_empty() {
        out["warning"] = json!("Le poste ne garde la trace d’aucun traitement. Rien ne dit quelles stratégies s’y appliquent.");
    }
    out["applied"] = applied.into_iter().map(|(_, e)| e).collect();
    out["skipped"] = json!(skipped);
    Ok(out)
}

/// Une seule demande, puis lecture de la date de traitement jusqu’à ce qu’elle avance.
pub(super) fn refresh(c: &dyn Cim, stop: Stop<'_>, wait: Duration) -> Res<Value> {
    let before = processed(c)?.at;
    check(stop)?;
    let code = c.invoke(Method::RefreshPolicies)?;
    if code != 0 {
        crate::effects::refused();
        return Err(format!(
            "Demande refusée par Windows (code {code}). {}",
            if code == 2 { "Accès refusé." } else { "Aucune actualisation lancée." }
        ));
    }
    for _ in 0..18 {
        if !sleep(wait, stop) {
            return Ok(json!({"verified":false,"message":"Suivi interrompu après la demande. Relisez les stratégies pour connaître le résultat."}));
        }
        // Une lecture manquée pendant le traitement ne dit rien du résultat.
        if let Ok(Processed { at: Some(at), errors }) = processed(c) {
            if before.is_none_or(|b| at > b) {
                let note = if errors.is_empty() { "" } else { " Des extensions ont signalé une erreur." };
                return Ok(json!({"verified":true,"errors":errors,"message":format!("Nouveau traitement observé le {}.{note}",stamp(at))}));
            }
        }
    }
    Ok(json!({"verified":false,"message":"Demande acceptée. Aucun nouveau traitement observé en 90 secondes. Relisez plus tard, la demande ne sera pas répétée."}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    const A: &str = "{31B2F340-016D-11D2-945F-00C04FB984F9}";
    const B: &str = "{AAAAAAAA-0000-0000-0000-000000000001}";
    const C: &str = "{BBBBBBBB-0000-0000-0000-000000000002}";

    struct Fake {
        gpo: Vec<Row>,
        links: Vec<Row>,
        /// Dates rendues à chaque lecture de l’état, la dernière répétée.
        ends: Vec<Res<&'static str>>,
        reads: Cell<usize>,
        sent: RefCell<usize>,
        code: u32,
    }
    fn fake() -> Fake {
        Fake { gpo: vec![], links: vec![], ends: vec![Ok("20261230080000.000000+060")], reads: Cell::new(0), sent: RefCell::new(0), code: 0 }
    }
    impl Cim for Fake {
        fn query(&self, _: &str, _: usize) -> Res<Vec<Row>> {
            panic!("espace de noms des stratégies attendu")
        }
        fn query_in(&self, space: Space, q: &str, _: usize) -> Res<Vec<Row>> {
            assert_eq!(space, Space::Policies);
            let copy = |rows: &[Row]| rows.iter().map(|r| Row(r.0.clone())).collect();
            if q.contains("RSOP_GPO") {
                return Ok(copy(&self.gpo));
            }
            if q.contains("RSOP_GPLink") {
                return Ok(copy(&self.links));
            }
            if self.ends.is_empty() {
                return Ok(vec![]);
            }
            let i = self.reads.replace(self.reads.get() + 1).min(self.ends.len() - 1);
            let end = self.ends[i].clone()?;
            Ok(vec![
                row(&[("displayName", "Registre"), ("endTime", end), ("error", "0")]),
                row(&[("displayName", "Scripts"), ("endTime", "20200101000000.000000+060"), ("error", "1274")]),
                row(&[("displayName", "Jamais"), ("endTime", "")]),
            ])
        }
        fn invoke(&self, m: Method<'_>) -> Res<u32> {
            assert_eq!(m, Method::RefreshPolicies);
            *self.sent.borrow_mut() += 1;
            Ok(self.code)
        }
    }
    fn gpo(guid: &str, name: &str, extra: &[(&str, &str)]) -> Row {
        let id = format!("cn={guid},cn=policies,cn=system,DC=exemple,DC=test");
        let mut r = row(&[("id", &id), ("guidName", guid), ("name", name), ("enabled", "true"), ("filterAllowed", "true"), ("accessDenied", "false"), ("version", "65537")]);
        for (k, v) in extra {
            r.0.insert(k.to_string(), v.to_string());
        }
        r
    }
    fn link(guid: &str, order: &str, extra: &[(&str, &str)]) -> Row {
        let target = format!("RSOP_GPO.id=\"cn={},cn=policies,cn=system,DC=exemple,DC=test\"", guid.to_lowercase());
        let mut r = row(&[("GPO", &target), ("appliedOrder", order), ("enabled", "true"), ("noOverride", "false")]);
        for (k, v) in extra {
            r.0.insert(k.to_string(), v.to_string());
        }
        r
    }

    #[test]
    fn appliquee_et_liee_restent_deux_reponses() {
        let mut c = fake();
        c.gpo = vec![gpo(B, "Postes", &[]), gpo(A, "Domaine", &[]), row(&[("id", "LocalGPO"), ("guidName", "Local Group Policy"), ("name", "Local Group Policy"), ("version", "0")])];
        c.links = vec![link(A, "2", &[("noOverride", "true")]), link(B, "0", &[]), link(B, "3", &[]), row(&[("GPO", "RSOP_GPO.id=\"LocalGPO\""), ("appliedOrder", "0")])];
        let out = read(&c, &|| false).unwrap();
        let brief: Vec<_> = out["applied"].as_array().unwrap().iter().map(|e| (e["name"].as_str().unwrap(), e["order"].as_u64().unwrap(), e["enforced"] == true)).collect();
        assert_eq!(brief, [("Domaine", 2, true), ("Postes", 3, false)]);
        assert_eq!(out["applied"][0]["guid"], A.trim_matches(['{', '}']).to_lowercase());
        assert_eq!(out["skipped"], json!([{"guid":null,"name":"Stratégie locale du poste","why":"Aucun réglage pour l’ordinateur"}]));
        assert_eq!(out["errors"], json!([{"name":"Scripts","code":1274}]));
        assert!(out["processed"].as_str().unwrap().starts_with("30/12/2026"));
        assert_eq!(read(&c, &|| true).unwrap_err(), STOPPED);
    }
    #[test]
    fn un_poste_sans_trace_ne_se_dit_pas_sans_strategie() {
        let mut c = fake();
        c.ends = vec![];
        let out = read(&c, &|| false).unwrap();
        assert!(out["warning"].as_str().unwrap_or("").contains("aucun traitement"), "{out}");
        // Un traitement daté, même vide, est une réponse.
        assert!(read(&fake(), &|| false).unwrap()["warning"].is_null());
        c.links = vec![link(A, "1", &[])];
        c.gpo = vec![gpo(A, "Domaine", &[])];
        assert!(read(&c, &|| false).unwrap()["warning"].is_null());
    }
    #[test]
    fn la_raison_d_un_ecart_est_celle_du_poste() {
        for (extra, links, why) in [
            (vec![("accessDenied", "true")], vec![], "Refusée"),
            (vec![("filterAllowed", "false")], vec![], "filtre WMI"),
            (vec![("enabled", "false")], vec![], "désactivée"),
            (vec![("version", "0")], vec![], "Aucun réglage"),
            (vec![], vec![link(C, "0", &[("enabled", "false")])], "Lien désactivé"),
            (vec![], vec![link(C, "0", &[("enabled", "false")]), link(C, "0", &[])], "non fournie"),
            (vec![], vec![], "non fournie"),
        ] {
            let mut c = fake();
            c.gpo = vec![gpo(C, "Essai", &extra)];
            c.links = links;
            let out = read(&c, &|| false).unwrap();
            assert!(out["skipped"][0]["why"].as_str().unwrap().contains(why), "{why} : {out}");
        }
        let mut c = fake();
        c.gpo = (0..=LIMIT).map(|i| gpo(&format!("{{AAAAAAAA-0000-0000-0000-{i:012}}}"), "x", &[])).collect();
        assert_eq!(read(&c, &|| false).unwrap()["truncated"], true);
    }
    #[test]
    fn l_actualisation_part_une_fois_et_ne_conclut_que_sur_une_date_nouvelle() {
        let old = Ok("20261230080000.000000+060");
        let new = Ok("20261230101500.000000+060");
        let mut c = fake();
        c.ends = vec![old.clone(), old.clone(), Err("occupé".into()), new];
        let out = refresh(&c, &|| false, Duration::ZERO).unwrap();
        assert_eq!((&out["verified"], *c.sent.borrow()), (&json!(true), 1));
        assert!(out["message"].as_str().unwrap().contains("signalé une erreur"));
        c = fake();
        let out = refresh(&c, &|| false, Duration::ZERO).unwrap();
        assert_eq!((&out["verified"], *c.sent.borrow()), (&json!(false), 1));
        c = fake();
        c.code = 2;
        assert!(refresh(&c, &|| false, Duration::ZERO).unwrap_err().contains("Accès refusé"));
        c = fake();
        assert_eq!(refresh(&c, &|| true, Duration::ZERO).unwrap_err(), STOPPED);
        assert_eq!(*c.sent.borrow(), 0);
        c.ends = vec![Err("refus".into())];
        assert_eq!(refresh(&c, &|| false, Duration::ZERO).unwrap_err(), "refus");
        assert_eq!(*c.sent.borrow(), 0, "sans date de départ lisible, rien ne part");
    }
    #[test]
    fn identifiant_de_strategie() {
        assert_eq!(guid(&format!("CN={A},CN=x")).unwrap(), "31b2f340-016d-11d2-945f-00c04fb984f9");
        for bad in ["", "LocalGPO", "{}", "{31B2F340}", "{31B2F340-016D-11D2-945F-00C04FB984FZ}", "{31B2F340-016D-11D2-945F00C04FB984F9-}"] {
            assert!(guid(bad).is_none(), "{bad}");
        }
    }
}
