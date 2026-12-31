//! Approbation du domaine et administrateurs locaux d’un poste, en lecture seule.
//! Aucune réparation, aucune jonction, aucun retrait de compte n’existe ici.
use super::*;

/// NETLOGON_VERIFY_STATUS_RETURNED : le poste a rendu le code de la vérification.
const VERIFIED: u32 = 0x80;
/// Une vérification rend deux codes. Celui de la connexion peut rester bon alors qu’elle échoue :
/// seul le sien compte, et seulement si le poste le signale.
fn outcome(verify: bool, flags: u32, verified: u32, connection: u32) -> Option<u32> {
    match (verify, flags & VERIFIED != 0) {
        (false, _) => Some(connection),
        (true, true) => Some(verified),
        (true, false) => None,
    }
}
/// Code rendu par le service Netlogon du poste, en français. Les champs restent séparés.
fn verdict(code: u32) -> (&'static str, String) {
    let text = match code {
        0 => return ("ok", "Approbation valide".into()),
        5 => "Accès refusé par le contrôleur au compte du poste",
        1311 => "Aucun contrôleur joignable depuis le poste",
        1355 => "Domaine introuvable depuis le poste",
        1786 => "Le poste n’a plus de secret d’approbation",
        1787 => "Le compte du poste est absent de l’annuaire",
        1788 | 1789 => "Approbation rompue entre le poste et le domaine",
        1792 => "Service Netlogon non démarré sur le poste",
        _ => return ("unknown", format!("Code Windows {code} non interprété")),
    };
    let state = if matches!(code, 1311 | 1355 | 1792) { "warn" } else { "bad" };
    (state, format!("{text} ({code})"))
}
struct Channel {
    status: u32,
    controller: String,
}
/// `last` : état du dernier usage. `now` : vérification demandée au poste à l’instant.
fn trust(domain: &str, last: Res<Channel>, now: Res<Channel>) -> Value {
    let row = |key: &str, title: &str, found: Res<Channel>| match found {
        Ok(c) => {
            let (state, value) = verdict(c.status);
            let controller = safe(c.controller.trim_start_matches('\\'));
            json!({"key":key,"title":title,"state":state,"value":value,"controller":controller})
        }
        Err(e) => json!({"key":key,"title":title,"state":"unknown","value":"Inconnu","detail":e}),
    };
    let lines = [row("last", "Dernier échange avec le domaine", last), row("now", "Vérification à l’instant", now)];
    let mut out = json!({"domain":domain,"at":stamp(OffsetDateTime::now_utc())});
    if lines.iter().all(|r| r["state"] == "unknown") {
        out["warning"] = json!("Aucune réponse exploitable du poste. L’approbation reste inconnue.");
    }
    out["lines"] = json!(lines);
    out
}

#[derive(Clone)]
struct Member {
    name: String,
    sid: String,
    group: bool,
}
fn admins(host: &str, group: &str, members: Vec<Member>, complete: bool) -> Value {
    let host = short(host);
    let mut rows: Vec<_> = members
        .into_iter()
        .map(|m| {
            let (domain, name) = m.name.split_once('\\').unwrap_or(("", &m.name));
            let origin = if m.sid.starts_with("S-1-12-1-") {
                "Compte ou rôle Microsoft Entra"
            } else if name.is_empty() || m.name.eq_ignore_ascii_case(&m.sid) {
                "Compte supprimé ou domaine injoignable"
            } else if domain.eq_ignore_ascii_case(host) {
                "Compte du poste"
            } else if domain.is_empty() || matches!(domain.to_uppercase().as_str(), "BUILTIN" | "NT AUTHORITY" | "AUTORITE NT" | "AUTORITÉ NT" | "NT SERVICE") {
                "Compte de Windows"
            } else {
                "Compte du domaine"
            };
            // Le compte intégré garde son identifiant même renommé. Celui du domaine finit aussi par 500.
            let builtin = origin == "Compte du poste" && m.sid.starts_with("S-1-5-21-") && m.sid.ends_with("-500");
            json!({"name":if name.is_empty(){safe(&m.sid)}else{safe(&m.name)},"sid":safe(&m.sid),"origin":origin,
                "kind":if m.group{"Groupe"}else{"Compte"},"builtin":builtin})
        })
        .collect();
    rows.sort_by_key(|r| (r["origin"].as_str().unwrap_or("").to_owned(), r["name"].as_str().unwrap_or("").to_lowercase()));
    let mut out = json!({"group":group,"members":rows,"complete":complete,"at":stamp(OffsetDateTime::now_utc())});
    if !complete {
        out["warning"] = json!("Liste incomplète. Le poste n’a pas tout rendu.");
    }
    out
}

#[cfg(windows)]
pub(super) mod native {
    use super::*;
    use windows::{
        core::{HSTRING, PWSTR},
        Win32::{
            NetworkManagement::NetManagement::*,
            Security::{
                Authorization::ConvertSidToStringSidW, CreateWellKnownSid, LookupAccountSidW,
                SidTypeAlias, SidTypeGroup, SidTypeWellKnownGroup, WinBuiltinAdministratorsSid, PSID,
                SECURITY_MAX_SID_SIZE, SID_NAME_USE,
            },
            Foundation::{LocalFree, HLOCAL},
        },
    };
    struct Buffer(*mut u8);
    impl Drop for Buffer {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = NetApiBufferFree(Some(self.0.cast()));
                }
            }
        }
    }
    fn text(raw: PWSTR) -> String {
        if raw.is_null() {
            return String::new();
        }
        unsafe { raw.to_string() }.unwrap_or_default()
    }
    fn failure(stage: &str, code: u32) -> String {
        let detail = match code {
            5 => "Accès refusé par le poste.",
            53 | 1722 => "Poste injoignable pour cette lecture.",
            1326 => "Authentification Windows refusée.",
            _ => "Lecture impossible.",
        };
        format!("{stage} : {detail} ({code})")
    }
    fn channel(host: &HSTRING, domain: &HSTRING, function: u32) -> Res<Channel> {
        let name = domain.as_ptr();
        let mut raw = Buffer(std::ptr::null_mut());
        // Pour ces fonctions, « Data » est l’adresse d’un pointeur vers le nom du domaine.
        let code = unsafe {
            I_NetLogonControl2(host, function, 2, std::ptr::from_ref(&name).cast(), &mut raw.0)
        };
        if code != 0 || raw.0.is_null() {
            return Err(failure("Approbation", code));
        }
        let info = unsafe { &*raw.0.cast::<NETLOGON_INFO_2>() };
        let status = outcome(function == NETLOGON_CONTROL_TC_VERIFY, info.netlog2_flags, info.netlog2_pdc_connection_status, info.netlog2_tc_connection_status)
            .ok_or("Le poste n’a pas rendu de résultat de vérification.")?;
        Ok(Channel { status, controller: text(info.netlog2_trusted_dc_name) })
    }
    pub(in super::super) fn trust(name: &str, domain: &str) -> Value {
        let host = HSTRING::from(format!(r"\\{name}"));
        let target = HSTRING::from(domain);
        super::trust(
            domain,
            channel(&host, &target, NETLOGON_CONTROL_TC_QUERY),
            channel(&host, &target, NETLOGON_CONTROL_TC_VERIFY),
        )
    }
    /// « Administrators » ou « Administrateurs » : le nom vient du poste, l’identifiant est universel.
    fn group(host: &HSTRING) -> Res<String> {
        let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
        let mut size = sid.len() as u32;
        let sid = PSID(sid.as_mut_ptr().cast());
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut name_size, mut domain_size) = (name.len() as u32, domain.len() as u32);
        let mut kind = SID_NAME_USE::default();
        unsafe {
            CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(sid), &mut size)
                .and_then(|_| {
                    LookupAccountSidW(host, sid, Some(PWSTR(name.as_mut_ptr())), &mut name_size, Some(PWSTR(domain.as_mut_ptr())), &mut domain_size, &mut kind)
                })
                .map_err(|e| failure("Groupe Administrateurs", e.code().0 as u32 & 0xffff))?;
        }
        String::from_utf16(&name[..name_size as usize]).map_err(|_| "Groupe Administrateurs : nom illisible.".into())
    }
    fn sid(value: PSID) -> String {
        let mut raw = PWSTR::null();
        if value.0.is_null() || unsafe { ConvertSidToStringSidW(value, &mut raw) }.is_err() {
            return String::new();
        }
        let out = text(raw);
        unsafe {
            LocalFree(Some(HLOCAL(raw.0.cast())));
        }
        out
    }
    pub(in super::super) fn admins(name: &str) -> Res<Value> {
        let host = HSTRING::from(if name.is_empty() { String::new() } else { format!(r"\\{name}") });
        let group = group(&host)?;
        let mut raw = Buffer(std::ptr::null_mut());
        let (mut read, mut total) = (0, 0);
        let code = unsafe {
            NetLocalGroupGetMembers(&host, &HSTRING::from(group.as_str()), 2, &mut raw.0, MAX_PREFERRED_LENGTH, &mut read, &mut total, None)
        };
        // 234 : la liste ne tient pas dans la réponse. Elle s’affiche, marquée incomplète.
        if !matches!(code, 0 | 234) || raw.0.is_null() {
            return Err(failure("Administrateurs locaux", code));
        }
        let rows = unsafe { std::slice::from_raw_parts(raw.0.cast::<LOCALGROUP_MEMBERS_INFO_2>(), read as usize) };
        let members = rows
            .iter()
            .map(|r| Member {
                name: text(r.lgrmi2_domainandname),
                sid: sid(r.lgrmi2_sid),
                group: matches!(r.lgrmi2_sidusage, SidTypeGroup | SidTypeAlias | SidTypeWellKnownGroup),
            })
            .collect();
        let host = if name.is_empty() { std::env::var("COMPUTERNAME").unwrap_or_default() } else { name.into() };
        Ok(super::admins(&host, &group, members, code == 0 && read == total))
    }

    #[test]
    fn les_administrateurs_du_poste_de_compilation() {
        let out = admins("").unwrap();
        assert!(!out["group"].as_str().unwrap().is_empty());
        let members = out["members"].as_array().unwrap();
        assert!(members.iter().any(|m| m["builtin"] == true && m["origin"] == "Compte du poste"), "{out}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn les_deux_lectures_du_canal_restent_separees() {
        let ok = |status| Ok(Channel { status, controller: r"\\dc1.exemple.test".into() });
        let out = trust("exemple.test", ok(0), ok(1787));
        assert_eq!((&out["lines"][0]["state"], &out["lines"][0]["controller"]), (&json!("ok"), &json!("dc1.exemple.test")));
        assert_eq!(out["lines"][1]["state"], "bad");
        assert!(out["lines"][1]["value"].as_str().unwrap().contains("absent de l’annuaire (1787)"));
        let out = trust("exemple.test", Err("refus".into()), ok(1311));
        assert_eq!((&out["lines"][0]["state"], &out["lines"][0]["detail"], &out["lines"][1]["state"]), (&json!("unknown"), &json!("refus"), &json!("warn")));
        assert!(out["warning"].is_null());
        // Deux réponses manquantes : la lecture est finie, mais elle ne dit rien.
        let mute = trust("exemple.test", Err("refus".into()), ok(64));
        assert!(mute["warning"].as_str().unwrap_or("").contains("reste inconnue"), "{mute}");
        assert_eq!(verdict(4242), ("unknown", "Code Windows 4242 non interprété".into()));
        for code in [5, 1786, 1788, 1789] {
            assert_eq!(verdict(code).0, "bad");
        }
    }
    #[test]
    fn la_verification_ne_se_confond_pas_avec_la_connexion() {
        // Connexion en place mais vérification refusée : Windows rend les deux codes, un drapeau dit lequel vaut.
        assert_eq!(outcome(false, 0xb0, 1787, 0), Some(0));
        assert_eq!(outcome(true, 0xb0, 1787, 0), Some(1787));
        assert_eq!(outcome(true, 0xb0, 0, 1311), Some(0));
        // Sans le drapeau, le poste n’a pas rendu de vérification : inconnu, jamais « valide ».
        assert_eq!(outcome(true, 0x30, 0, 0), None);
    }
    #[test]
    fn l_origine_de_chaque_administrateur_est_dite() {
        let m = |name: &str, sid: &str, group| Member { name: name.into(), sid: sid.into(), group };
        let out = admins("PC-01.exemple.test", "Administrateurs", vec![
            m(r"EXEMPLE\Admins du domaine", "S-1-5-21-1-2-3-512", true),
            m(r"pc-01\Support", "S-1-5-21-9-9-9-500", false),
            m(r"PC-01\local", "S-1-5-21-9-9-9-1001", false),
            m("", "S-1-5-21-7-7-7-1500", false),
            m(r"NT AUTHORITY\INTERACTIVE", "S-1-5-4", true),
            m(r"PC-010\autre", "S-1-5-21-8-8-8-1001", false),
            m(r"EXEMPLE\Administrateur", "S-1-5-21-1-2-3-500", false),
            m(r"Autorité NT\Système", "S-1-5-18", false),
            // Un compte disparu garde parfois son identifiant pour nom.
            m("S-1-5-21-7-7-7-1501", "S-1-5-21-7-7-7-1501", false),
            m("", "S-1-12-1-11-22-33-44", false),
            m(r"AzureAD\DemoSept", "S-1-12-1-55-66-77-88", false),
        ], false);
        let rows: Vec<_> = out["members"].as_array().unwrap().iter().map(|r| (r["name"].as_str().unwrap(), r["origin"].as_str().unwrap(), r["builtin"] == true)).collect();
        assert_eq!(rows, [
            (r"Autorité NT\Système", "Compte de Windows", false),
            (r"NT AUTHORITY\INTERACTIVE", "Compte de Windows", false),
            (r"EXEMPLE\Administrateur", "Compte du domaine", false),
            (r"EXEMPLE\Admins du domaine", "Compte du domaine", false),
            (r"PC-010\autre", "Compte du domaine", false),
            (r"PC-01\local", "Compte du poste", false),
            (r"pc-01\Support", "Compte du poste", true),
            // Ces rôles n’ont pas de nom lisible sur le poste. Ils ne sont ni supprimés, ni du domaine.
            (r"AzureAD\DemoSept", "Compte ou rôle Microsoft Entra", false),
            ("S-1-12-1-11-22-33-44", "Compte ou rôle Microsoft Entra", false),
            ("S-1-5-21-7-7-7-1500", "Compte supprimé ou domaine injoignable", false),
            ("S-1-5-21-7-7-7-1501", "Compte supprimé ou domaine injoignable", false),
        ]);
        assert_eq!((&out["complete"], &out["members"][3]["kind"]), (&json!(false), &json!("Groupe")));
        assert_eq!(out["warning"], "Liste incomplète. Le poste n’a pas tout rendu.");
        assert!(admins("PC-01", "Administrateurs", vec![], true)["warning"].is_null());
    }
}
