//! Qui a modifié un compte, un poste ou un groupe, d’après le journal Sécurité
//! d’un contrôleur à la fois. Un contrôleur ne garde que les gestes faits chez lui.
//! Aucun texte brut du journal n’est rendu et rien n’est conservé.
use super::{active, browse, json, lockouts, permitted, Data, Directory, Result, Value};

const UNREADABLE: &str = "Événement de modification incomplet ou inattendu. Lecture interrompue.";
const NEED_CARD: &str = "Relisez la fiche avant de consulter le journal Sécurité.";
pub(super) const DAYS: [u64; 4] = [1, 3, 7, 30];
/// Événements lus au plus sur un contrôleur, avant tri des doublons.
pub(super) const LIMIT: usize = 200;

/// Champs demandés à Windows, dans l’ordre de `Raw`.
pub(super) const FIELDS: [&str; 9] = [
    "TargetUserName", "TargetSid", "SubjectUserName", "SubjectDomainName", "SubjectUserSid",
    "MemberName", "MemberSid", "OldTargetUserName", "NewTargetUserName",
];

#[derive(Clone, Default)]
pub(super) struct Raw {
    pub(super) id: u64,
    /// Date de l’événement, en secondes.
    pub(super) at: i64,
    pub(super) fields: [Option<String>; FIELDS.len()],
}

/// Une plage plutôt qu’une liste : Windows refuse un filtre à trop de conditions.
/// Les verrouillages (4740) ont leur propre lecture. `band` garde les réussites.
pub(super) fn filter(sid: &str, days: u64) -> Result<String> {
    if !DAYS.contains(&days) || !domain_sid(sid) {
        return Err("Période ou identifiant incompatible avec une recherche dans le journal.".into());
    }
    let age = days * 86_400_000;
    Ok(format!("*[System[Provider[@Name='Microsoft-Windows-Security-Auditing'] and ((EventID >= 4720 and EventID <= 4767 and EventID != 4740) or EventID=4781) and band(Keywords,9007199254740992) and TimeCreated[timediff(@SystemTime) >= 0 and timediff(@SystemTime) <= {age}]] and EventData[Data[@Name='TargetSid']='{sid}' or Data[@Name='MemberSid']='{sid}']]"))
}

fn domain_sid(sid: &str) -> bool {
    sid.strip_prefix("S-1-5-21-").is_some_and(|rest| {
        let parts: Vec<_> = rest.split('-').collect();
        parts.len() == 4 && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u32>().is_ok())
    })
}

enum What {
    /// Portée sur l’objet lui-même.
    Said(&'static str),
    /// Compte modifié : Windows l’écrit aussi à côté de chaque geste plus précis.
    Changed(&'static str),
    Renamed,
    Added,
    Removed,
}

/// Libellés de Microsoft pour les événements 4720 à 4781.
fn what(id: u64) -> Option<What> {
    use What::*;
    Some(match id {
        4720 => Said("Compte créé"),
        4722 => Said("Compte activé"),
        4723 => Said("Mot de passe changé par la personne"),
        4724 => Said("Mot de passe réinitialisé"),
        4725 => Said("Compte désactivé"),
        4726 => Said("Compte supprimé"),
        4738 => Changed("Compte modifié"),
        4741 => Said("Compte de poste créé"),
        4742 => Changed("Compte de poste modifié"),
        4743 => Said("Compte de poste supprimé"),
        4767 => Said("Compte déverrouillé"),
        4781 => Renamed,
        4727 | 4731 | 4744 | 4749 | 4754 | 4759 => Said("Groupe créé"),
        4730 | 4734 | 4748 | 4753 | 4758 | 4763 => Said("Groupe supprimé"),
        4735 | 4737 | 4745 | 4750 | 4755 | 4760 => Changed("Groupe modifié"),
        4764 => Said("Type du groupe modifié"),
        4728 | 4732 | 4746 | 4751 | 4756 | 4761 => Added,
        4729 | 4733 | 4747 | 4752 | 4757 | 4762 => Removed,
        _ => return None,
    })
}

/// Nom affichable d’un membre : première partie de son nom distinctif.
fn first_part(dn: &str) -> String {
    let mut name = String::new();
    let mut letters = dn.split_once('=').map_or(dn, |(_, v)| v).chars();
    while let Some(c) = letters.next() {
        match c {
            ',' => break,
            '\\' => name.extend(letters.next()),
            _ => name.push(c),
        }
    }
    name
}

/// `None` pour un événement sans intérêt ici. Une erreur interrompt la lecture :
/// un événement qui ne concerne pas l’objet demandé n’est jamais affiché.
pub(super) fn line(sid: &str, raw: &Raw) -> Result<Option<Value>> {
    // Windows écrit « - » pour un champ vide.
    let clean = |i: usize| raw.fields[i].as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "-");
    if raw.fields.iter().flatten().any(|s| s.len() > 1024 || s.chars().any(char::is_control)) {
        return Err(UNREADABLE.into());
    }
    let [target, target_sid, user, domain, user_sid, member, member_sid, old, new] = std::array::from_fn(clean);
    let is = |other: Option<&str>| other.is_some_and(|o| o.eq_ignore_ascii_case(sid));
    let on_it = is(target_sid);
    if raw.at <= 0 || (!on_it && !is(member_sid)) {
        return Err(UNREADABLE.into());
    }
    let Some(kind) = what(raw.id) else {
        return Ok(None);
    };
    let unknown = || "nom non lu".to_string();
    let (label, detail, vague) = match kind {
        What::Said(text) if on_it => (text, None, false),
        What::Changed(text) if on_it => (text, None, true),
        What::Renamed if on_it => {
            let (Some(old), Some(new)) = (old, new) else {
                return Err(UNREADABLE.into());
            };
            ("Nom de compte changé", Some(format!("{old} → {new}")), false)
        }
        // Le groupe lu a gagné ou perdu un membre, ou bien l’objet lu a changé de groupe.
        What::Added if on_it => ("Membre ajouté", Some(member.map_or_else(unknown, first_part)), false),
        What::Removed if on_it => ("Membre retiré", Some(member.map_or_else(unknown, first_part)), false),
        What::Added => ("Ajouté au groupe", Some(target.map_or_else(unknown, str::to_string)), false),
        What::Removed => ("Retiré du groupe", Some(target.map_or_else(unknown, str::to_string)), false),
        _ => return Err(UNREADABLE.into()),
    };
    let author = match (user_sid, user) {
        (Some("S-1-5-18"), _) => "Le système".into(),
        (Some("S-1-5-7"), _) => "Connexion anonyme".into(),
        (Some(s), _) if s.eq_ignore_ascii_case(sid) => "Le compte lui-même".into(),
        (_, Some(name)) => domain.map_or_else(|| name.to_string(), |d| format!("{d}\\{name}")),
        _ => "Auteur non lu".into(),
    };
    Ok(Some(json!({"at":raw.at,"label":label,"detail":detail,"author":author,"vague":vague})))
}

/// Lignes de la plus récente à la plus ancienne. `oldest` : premier événement du
/// journal, `since` : début de la période demandée, tous deux en secondes.
pub(super) fn report(mut rows: Vec<Value>, limited: bool, oldest: Option<i64>, since: i64) -> Value {
    let at = |r: &Value| r["at"].as_i64().unwrap_or_default();
    // « Compte modifié » n’apprend rien à côté du geste précis écrit au même moment.
    let precise: Vec<(i64, Value)> = rows.iter().filter(|r| r["vague"] == false).map(|r| (at(r), r["author"].clone())).collect();
    rows.retain(|r| r["vague"] == false || !precise.iter().any(|(t, a)| (at(r) - t).abs() <= 2 && *a == r["author"]));
    rows.sort_by_key(|r| std::cmp::Reverse(at(r)));
    for row in &mut rows {
        if let Some(o) = row.as_object_mut() {
            o.remove("vague");
        }
    }
    json!({"rows":rows,"limited":limited,"covered":oldest.map(|o| o <= since),"oldest":oldest})
}

/// Forme écrite d’un identifiant de sécurité, du domaine ou non.
pub(super) fn sid(bytes: &[u8]) -> Option<String> {
    let count = usize::from(*bytes.get(1)?);
    if bytes[0] != 1 || !(1..=15).contains(&count) || bytes.len() != 8 + 4 * count {
        return None;
    }
    let authority = bytes[2..8].iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
    let parts = bytes[8..].chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]));
    Some(parts.fold(format!("S-1-{authority}"), |text, n| format!("{text}-{n}")))
}

struct Request<'a> {
    object: browse::Request,
    account: &'a str,
    days: u64,
    controller: Option<&'a str>,
}
/// La page ne fournit ni SID ni filtre. Un contrôleur nommé doit figurer dans la
/// liste que Windows vient de rendre.
fn prepare(v: &Value) -> Result<Request<'_>> {
    let keys = ["action", "id", "dn", "kind", "account", "days", "controller"];
    let known = v.as_object().is_some_and(|o| o.keys().all(|k| keys.contains(&k.as_str())));
    if !known || v["action"] != "DirectoryChanges" {
        return Err(NEED_CARD.into());
    }
    let account = v["account"].as_str().filter(|s| !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control));
    let controller = match v.get("controller") {
        None => None,
        Some(name) => Some(name.as_str().filter(|n| lockouts::controller(n, &active().domain)).ok_or(NEED_CARD)?),
    };
    Ok(Request {
        object: browse::Request::parse(&json!({"action":"DirectoryBrowse","op":"detail","kind":v["kind"],"id":v["id"],"dn":v["dn"]}))?,
        account: account.ok_or(NEED_CARD)?,
        days: v["days"].as_u64().filter(|d| DAYS.contains(d)).ok_or(NEED_CARD)?,
        controller,
    })
}

#[cfg(any(windows, test))]
fn read(request: &Request, check: &dyn Fn() -> Result<()>) -> Data {
    let domain = &active().domain;
    let target = super::ldap::lockout_target(&request.object, request.account, false, None, check)?;
    let sid = lockouts::sid_text(&target.sid)?;
    let pdc = lockouts::pdc(domain);
    let (located, complete) = lockouts::locate(domain, check)?;
    let (others, all) = lockouts::others(domain, &target.dc, pdc.as_deref(), located);
    let mut list: Vec<String> = pdc.into_iter().collect();
    if !list.iter().any(|name| name.eq_ignore_ascii_case(&target.dc)) {
        list.push(target.dc);
    }
    list.extend(others);
    let source = match request.controller {
        None => list[0].clone(),
        Some(name) => list.iter().find(|n| n.eq_ignore_ascii_case(name)).cloned().ok_or(
            "Ce contrôleur n’est plus proposé par Windows. Reprenez la lecture depuis le premier.",
        )?,
    };
    let since = crate::clock::utc().unix_timestamp() - request.days as i64 * 86_400;
    let day = |at: i64| time::OffsetDateTime::from_unix_timestamp(at).map(lockouts::precise_utc).ok();
    let journal = lockouts::journal::changes(&source, &sid, request.days, check).and_then(|(raws, limited, oldest)| {
        let rows = raws.iter().filter_map(|raw| line(&sid, raw).transpose()).collect::<Result<Vec<_>>>()?;
        let mut result = report(rows, limited, oldest, since);
        for row in result["rows"].as_array_mut().into_iter().flatten() {
            row["when"] = json!(row["at"].as_i64().and_then(day));
        }
        result["oldest"] = json!(oldest.and_then(day));
        Ok(result)
    });
    // Un journal refusé garde la liste, pour lire un autre contrôleur.
    let mut result = match journal {
        Err(why) if why == browse::CANCELLED => return Err(why),
        Err(why) => json!({"error":why}),
        Ok(result) => result,
    };
    result["source"] = json!(source);
    result["controllers"] = json!(list);
    result["complete"] = json!(complete && all);
    Ok(result)
}

impl Directory {
    pub(crate) fn changes(&mut self, v: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.expire();
        permitted(false)?;
        let request = prepare(v)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (request.object, request.account, request.days, request.controller);
            Err(super::WINDOWS.into())
        }
        #[cfg(any(windows, test))]
        {
            let mut result = self.signed(stop, |check| read(&request, check))?;
            result["id"] = v["id"].clone();
            Ok(result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-1-2-3-1105";
    const OTHER: &str = "S-1-5-21-1-2-3-1200";

    fn event(id: u64, fields: &[(&str, &str)]) -> Raw {
        let mut raw = Raw { id, at: 1_800_000_000, ..Raw::default() };
        for (name, value) in [("SubjectUserName", "tech.un"), ("SubjectDomainName", "EXEMPLE"), ("SubjectUserSid", OTHER)].iter().chain(fields) {
            raw.fields[FIELDS.iter().position(|f| f == name).unwrap()] = Some(value.to_string());
        }
        raw
    }
    fn said(id: u64, fields: &[(&str, &str)]) -> (String, String, String) {
        let row = line(SID, &event(id, fields)).unwrap().unwrap();
        let text = |k: &str| row[k].as_str().unwrap_or("–").to_string();
        (text("label"), text("detail"), text("author"))
    }
    fn row(label: &str, detail: &str, author: &str) -> (String, String, String) {
        (label.into(), detail.into(), author.into())
    }

    #[test]
    fn filtre_borne() {
        let f = filter(SID, 7).unwrap();
        assert!(f.contains("<= 604800000") && f.matches(SID).count() == 2 && f.contains("EventID != 4740"));
        assert_eq!(f.matches('[').count(), f.matches(']').count());
        for (sid, days) in [(SID, 2), (SID, 0), ("S-1-5-21-1-2-3", 1), ("S-1-5-18", 1), ("S-1-5-21-1-2-3-4'] or *[", 1), ("S-1-5-21-1-2-3-99999999999", 1), ("", 1)] {
            assert!(filter(sid, days).is_err(), "{sid} {days}");
        }
    }

    #[test]
    fn chaque_geste_en_francais() {
        let me = ("TargetSid", SID);
        assert_eq!(said(4724, &[me]), row("Mot de passe réinitialisé", "–", "EXEMPLE\\tech.un"));
        assert_eq!(said(4743, &[me]).0, "Compte de poste supprimé");
        assert_eq!(said(4723, &[me, ("SubjectUserSid", SID)]).2, "Le compte lui-même");
        assert_eq!(said(4742, &[me, ("SubjectUserSid", "S-1-5-18")]).2, "Le système");
        assert_eq!(said(4738, &[me, ("SubjectUserSid", "S-1-5-7")]).2, "Connexion anonyme");
        assert_eq!(said(4720, &[me, ("SubjectUserName", "-"), ("SubjectDomainName", "-")]).2, "Auteur non lu");
        assert_eq!(said(4781, &[me, ("OldTargetUserName", "a.b"), ("NewTargetUserName", "a.c")]).1, "a.b → a.c");
        // Le même événement se lit des deux côtés.
        assert_eq!(said(4728, &[("TargetSid", OTHER), ("TargetUserName", "GG Compta"), ("MemberSid", SID)]), row("Ajouté au groupe", "GG Compta", "EXEMPLE\\tech.un"));
        assert_eq!(said(4757, &[me, ("MemberSid", OTHER), ("MemberName", r"CN=Durand\, Léa,OU=Est,DC=exemple,DC=test")]).1, "Durand, Léa");
        assert_eq!(said(4733, &[me, ("MemberSid", OTHER), ("MemberName", "-")]).1, "nom non lu");
        // Quatre familles de groupes, sécurité et distribution, disent la même chose.
        for (label, ids) in [
            ("Groupe créé", [4727, 4731, 4754, 4749]),
            ("Groupe supprimé", [4730, 4734, 4758, 4763]),
            ("Groupe modifié", [4735, 4737, 4755, 4745]),
        ] {
            ids.iter().for_each(|id| assert_eq!(said(*id, &[me]).0, label, "{id}"));
        }
    }

    #[test]
    fn evenement_etranger_ou_incomplet() {
        let me = ("TargetSid", SID);
        assert!(line(SID, &event(4739, &[me])).unwrap().is_none(), "sans intérêt, la lecture continue");
        for (id, fields) in [
            (4724, vec![("TargetSid", OTHER)]),
            (4724, vec![]),
            // Membre d’un groupe : une création ne le concerne pas.
            (4727, vec![("TargetSid", OTHER), ("MemberSid", SID)]),
            (4781, vec![me, ("OldTargetUserName", "a")]),
            (4724, vec![me, ("SubjectUserName", "a\nb")]),
        ] {
            assert!(line(SID, &event(id, &fields)).is_err(), "{id} {fields:?}");
        }
        assert!(line(SID, &Raw { at: 0, ..event(4724, &[me]) }).is_err());
        let long = "x".repeat(1025);
        assert!(line(SID, &event(4724, &[me, ("SubjectUserName", &long)])).is_err());
    }

    #[test]
    fn identifiants_ecrits() {
        let sid = |bytes: &[u8]| super::sid(bytes);
        assert_eq!(sid(&[1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]).unwrap(), "S-1-5-18");
        assert_eq!(sid(&[1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0]).unwrap(), "S-1-5-32-544");
        for bad in [&[][..], &[1], &[1, 0, 0, 0, 0, 0, 0, 5], &[2, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0], &[1, 2, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]] {
            assert!(sid(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn demande_bornee() {
        let dn = format!("CN=Exemple,OU=Test,{}", active().scope);
        let good = json!({"action":"DirectoryChanges","id":"01010101-0101-0101-0101-010101010101","dn":dn,"kind":"group","account":"GG Exemple","days":7});
        assert!(prepare(&good).is_ok());
        let named = |name: &str| {
            let mut v = good.clone();
            v["controller"] = json!(name);
            prepare(&v).is_ok()
        };
        assert!(named(&format!("dc1.{}", active().domain)) && !named("dc1.ailleurs.test") && !named("dc1\\x"));
        for (key, value) in [("days", json!(2)), ("days", json!("7")), ("kind", json!("ou")), ("sid", json!("S-1-5-18")), ("account", json!("")), ("dn", json!("CN=A,DC=ailleurs")), ("action", json!("DirectoryLockouts"))] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(prepare(&bad).is_err(), "{key}");
        }
    }

    #[test]
    fn rapport_sans_doublon() {
        let at = |id, at, by: &str| line(SID, &Raw { at, ..event(id, &[("TargetSid", SID), ("SubjectUserName", by)]) }).unwrap().unwrap();
        let r = report(vec![at(4738, 100, "un"), at(4724, 101, "un"), at(4738, 101, "deux"), at(4738, 200, "un"), at(4725, 300, "un")], false, Some(50), 90);
        let labels: Vec<_> = r["rows"].as_array().unwrap().iter().map(|r| (r["at"].as_i64().unwrap(), r["label"].as_str().unwrap())).collect();
        assert_eq!(labels, [(300, "Compte désactivé"), (200, "Compte modifié"), (101, "Mot de passe réinitialisé"), (101, "Compte modifié")]);
        assert!(r["covered"] == true && r["rows"][0].get("vague").is_none());
        assert_eq!(report(vec![], true, Some(91), 90)["covered"], false, "le journal ne remonte pas assez loin");
        assert!(report(vec![], false, None, 90)["covered"].is_null(), "début du journal non lu");
    }
}
