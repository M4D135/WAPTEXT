//! Le parc et le dépôt fictifs. Tout se déduit du rang du poste : deux essais du
//! même nombre de postes voient le même parc. Les dates partent de l’horloge de
//! la console. Les trois premiers postes existent aussi dans l’annuaire fictif.
use super::{
    comptes::{NORD, SUD},
    taches::File,
};
use serde_json::{json, Value};
use time::{Duration, OffsetDateTime};

pub(crate) const DOMAINE: &str = "wxdemo.local";
const SITES: [&str; 4] = ["AA", "BB", "CC", "DD"];
const SERVICES: [&str; 4] = ["123", "210", "305", "412"];
const GO: u64 = 1_073_741_824;

/// Un poste : sa fiche, ce qui y est installé et sa file de tâches.
pub(crate) struct Poste {
    /// Colonnes de la table des postes. Un sous-objet se lit par `host_info/…`.
    pub(crate) fiche: Value,
    /// L’agent tient sa liaison avec le serveur.
    pub(crate) connecte: bool,
    pub(crate) paquets: Vec<Value>,
    pub(crate) logiciels: Vec<Value>,
    pub(crate) correctifs: Vec<Value>,
    pub(crate) audits: Vec<Value>,
    pub(crate) file: File,
    /// Paquets dont la prochaine installation échouera ici.
    pub(crate) echecs: Vec<String>,
}
impl Poste {
    pub(crate) fn uuid(&self) -> &str {
        self.fiche["uuid"].as_str().unwrap_or("")
    }
    pub(crate) fn nom(&self) -> &str {
        self.fiche["computer_name"].as_str().unwrap_or("")
    }
    pub(crate) fn paquet(&self, nom: &str) -> Option<&Value> {
        self.paquets.iter().find(|p| p["package"] == nom)
    }
    /// Refaire l’état publié d’après les paquets, comme le serveur à chaque relevé.
    pub(crate) fn publier(&mut self, quand: OffsetDateTime) {
        let etiquette = |p: &Value| {
            let texte = |k: &str| p[k].as_str().unwrap_or("").to_owned();
            format!("{} (={})", texte("package"), texte("version"))
        };
        let erreurs: Vec<_> = self
            .paquets
            .iter()
            .filter(|p| p["install_status"] == "ERROR")
            .map(etiquette)
            .collect();
        let audits = |etat: &str| self.paquets.iter().any(|p| p["last_audit_status"] == etat);
        let audit = ["ERROR", "WARNING"].into_iter().find(|s| audits(s)).unwrap_or("OK");
        let suivi = &mut self.fiche["last_update_status"];
        if suivi.is_null() {
            *suivi = json!({"upgrades":[],"pending":{"install":[],"additional":[],"upgrade":[],"remove":[]}});
        }
        suivi["errors"] = json!(erreurs);
        suivi["audit_status"] = json!(audit);
        suivi["date"] = json!(date(quand));
        suivi["updated_on"] = json!(date(quand));
        suivi["running_tasks"] = json!(self.file.en_cours.iter().map(|t| t.titre()).collect::<Vec<_>>());
        let retard = suivi["upgrades"].as_array().is_some_and(|l| !l.is_empty());
        let etat = if !erreurs.is_empty() {
            "ERROR"
        } else if retard {
            "TO-UPGRADE"
        } else {
            "OK"
        };
        self.fiche["host_status"] = json!(etat);
        self.fiche["audit_status"] = json!(audit);
        self.fiche["last_seen_on"] = json!(date(quand));
    }
}

/// Date écrite comme WAPT 2.7 : UTC, microsecondes et zone.
pub(crate) fn date(t: OffsetDateTime) -> String {
    format!("{}+00:00", sans_zone(t))
}
/// Les agents plus anciens omettent la zone.
fn sans_zone(t: OffsetDateTime) -> String {
    let (j, h) = (t.date(), t.time());
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}",
        j.year(),
        j.month() as u8,
        j.day(),
        h.hour(),
        h.minute(),
        h.second(),
        h.microsecond()
    )
}

/// Une version d’un paquet dans le dépôt, avec les champs que WAPT publie.
pub(crate) fn version(nom: &str, titre: &str, version: &str, plus: Value) -> Value {
    let mut p = json!({
        "package":nom,"name":titre,"version":version,"architecture":"all","section":"base",
        "priority":"optional","maturity":"PROD","locale":"all","target_os":"windows",
        "description":format!("{titre}, paquet de démonstration"),
        "description_fr":format!("{titre}, paquet de démonstration"),
        "categories":"Utilitaires","maintainer":"Atelier fictif","editor":"Éditeur fictif",
        "keywords":["démo"],"licence":"Libre","homepage":"","depends":"","conflicts":"",
        "impacted_process":"","audit_schedule":"","min_wapt_version":"2.0","installed_size":0,
        "min_os_version":"10.0","max_os_version":"","forced_install_on":null,"valid_from":null,
        "valid_until":null,"changelog":"","signer":"Atelier fictif","signature_date":"2026-11-02T09:00:00",
        "size":24_117_248,"repo":"wapt","repo_url":"https://wapt.wxdemo.local/wapt",
        "filename":format!("{nom}_{version}_all.wapt"),
        "package_uuid":format!("{nom}-{version}")
    });
    if let (Some(p), Some(plus)) = (p.as_object_mut(), plus.as_object()) {
        p.extend(plus.clone());
    }
    p
}
pub(crate) fn depot() -> Vec<Value> {
    let rien = || json!({});
    vec![
        version("demo-archiveur", "Archiveur démo", "23.1-1", rien()),
        version("demo-archiveur", "Archiveur démo", "24.0-2", rien()),
        version("demo-archiveur", "Archiveur démo", "24.10-1", rien()),
        version("demo-navigateur", "Navigateur démo", "127.0-1", json!({"impacted_process":"navigateur-demo","audit_schedule":"1d"})),
        version("demo-navigateur", "Navigateur démo", "128.0-1", json!({"impacted_process":"navigateur-demo","audit_schedule":"1d"})),
        version("demo-lecteur", "Lecteur démo", "5.2-4", json!({"audit_schedule":"1d"})),
        version("demo-polices", "Polices démo", "1.0-1", rien()),
        version("demo-bureau", "Bureau démo", "7.6-2", json!({"depends":"demo-polices","size":412_000_000})),
        version("demo-agenda", "Agenda démo", "3.4-1", json!({"architecture":"x64"})),
        version("demo-agenda", "Agenda démo", "3.5-1", json!({"architecture":"x64","maturity":"PREPROD"})),
        version("demo-ancien", "Ancien archiveur démo", "9.0-7", json!({"conflicts":"demo-archiveur"})),
        version("demo-socle", "Socle des postes", "12", json!({"section":"group","depends":"demo-archiveur,demo-navigateur,demo-lecteur"})),
        version("demo-regles-windows", "Règles Windows Update", "4", json!({"section":"wsus"})),
    ]
}
/// Rang d’une version : chaque nombre compte, 24.10 suit donc 24.9.
fn rang(version: &Value) -> Vec<u64> {
    let texte = version.as_str().unwrap_or("");
    texte.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}
pub(crate) fn recente<'a>(versions: impl Iterator<Item = &'a Value>) -> Option<&'a Value> {
    versions.max_by_key(|p| rang(&p["version"]))
}
/// Ce qu’un agent installe quand la demande ne donne que le nom.
pub(crate) fn derniere<'a>(depot: &'a [Value], nom: &str) -> Option<&'a Value> {
    recente(depot.iter().filter(|p| p["package"] == nom && p["maturity"] == "PROD"))
}

/// Paquet présent sur un poste, au format du serveur.
pub(crate) fn pose(poste: &str, modele: &Value, etat: &str, quand: OffsetDateTime) -> Value {
    let (nom, version) = (&modele["package"], &modele["version"]);
    let texte = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let journal = format!("Installing {} {}\nexit code: {}", texte(nom), texte(version), if etat == "ERROR" { "1603" } else { "0" });
    json!({
        "host":poste,"package":nom,"name":modele["name"],"version":version,
        "architecture":modele["architecture"],"section":modele["section"],"maturity":modele["maturity"],
        "locale":"all","priority":"optional","signer":modele["signer"],"description":modele["description"],
        "package_uuid":modele["package_uuid"],"install_status":etat,"install_date":date(quand),
        "install_output":journal,"install_params":"{}","uninstall_key":[],"explicit_by":"pilote",
        "impacted_process":[],"depends":[],"conflicts":[],"repo_url":modele["repo_url"],
        "last_audit_status":if modele["audit_schedule"]==""{Value::Null}else{json!("OK")},
        "last_audit_on":if modele["audit_schedule"]==""{Value::Null}else{json!(date(quand))},
        "last_audit_output":null,"next_audit_on":null
    })
}

pub(crate) fn postes(n: usize, depot: &[Value]) -> Vec<Poste> {
    let maintenant = crate::clock::utc();
    (1..=n).map(|i| poste(i, n, depot, maintenant)).collect()
}
fn poste(i: usize, n: usize, depot: &[Value], maintenant: OffsetDateTime) -> Poste {
    let tous = |pas: usize| i % pas == 0;
    let site = SITES[(i - 1) % 4];
    let rang = (i - 1) / 4 + 1;
    let nom = format!("P990001{site}{}{rang:03}", SERVICES[(rang - 1) / 3 % 4]);
    // Quatre fiches que rien ne permet de cibler, dans un parc assez grand.
    let uuid = match i {
        37 if n >= 40 => "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF".into(),
        38 if n >= 40 => "00000000-0000-0000-0000-000000000000".into(),
        39 if n >= 40 => "A0000000-0000-4000-8000-0000000BEEF1".into(),
        40 if n >= 40 => "a0000000-0000-4000-8000-0000000beef1".into(),
        _ => format!("00000000-0000-4000-8000-{i:012}"),
    };
    let fqdn = format!("{nom}.{DOMAINE}");
    let connecte = !tous(3);
    let vu = maintenant
        - if connecte {
            Duration::minutes(1 + i as i64 % 50)
        } else if tous(30) {
            Duration::days(100)
        } else if tous(9) {
            Duration::days(40)
        } else {
            Duration::hours(5 + i as i64 % 40)
        };
    let ancien = tous(8);
    let quand = |t| if ancien { sans_zone(t) } else { date(t) };
    let jamais = tous(23);
    let releve = vu - Duration::days(if tous(11) { 45 } else { 0 }) - Duration::hours(2);
    let portable = !tous(3);
    let compte = format!("WXDEMO\\demo.u{i:03}");
    let (dix, disque) = (tous(6), 238 * GO);
    let libre = if tous(12) { disque / 33 } else { disque / 2 - i as u64 * GO / 4 };
    let ip = format!("192.0.2.{}", i % 200 + 10);
    let mac = format!("02:00:00:00:{:02x}:{:02x}", i / 256, i % 256);
    let reseau = json!([{"mac":mac,"iface":"Ethernet","addr":[{"addr":ip,"netmask":"255.255.255.0","broadcast":"192.0.2.255","connected":true}]}]);
    let modele = if portable { "Portable fictif 14" } else { "Station fictive 10" };
    let serie = if tous(14) { "To be filled by O.E.M.".into() } else { format!("DEMO-{i:06}") };
    let edition = if dix { "Windows 10 Pro" } else { "Windows 11 Pro" };
    let compilation = if dix { "10.0.19045" } else { "10.0.22631" };
    let relatif = |v: Value| if jamais { Value::Null } else { v };
    // Une fiche complète. Chaque colonne connue du serveur y est, vide au besoin.
    let mut fiche = json!({
        "uuid":uuid,"asset_type":"host","computer_fqdn":fqdn,"computer_name":nom,
        "description":"Poste de démonstration","computer_type":if portable{"Laptop"}else{"Desktop"},
        "computer_architecture":"x64","manufacturer":"Fabricant fictif",
        "productname":if tous(13){Value::Null}else{json!(modele)},"serialnr":serie,
        "host_certificate":null,"registration_auth_user":"wxdemo\\inscription",
        "authorized_certificates_sha256":[if matches!(site,"AA"|"BB"){NORD}else{SUD}],
        "os_name":edition,"os_version":compilation,"os_architecture":"x64","platform":"Windows",
        "connected_users":if tous(13)||!connecte{json!([])}else{json!([compte])},
        "connected_ips":[ip],"mac_addresses":[mac],"gateways":["192.0.2.254"],"networks":["192.0.2.0/24"],
        "dnsdomain":DOMAINE,"computer_ad_site":if tous(13){Value::Null}else{json!(format!("SITE-{site}"))},
        "computer_ad_ou":if tous(31){Value::Null}else{json!(format!("OU=990_{site},OU=SITES,OU=WINDOWS 11,OU=Postes,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local"))},
        "computer_ad_groups":[],"server_uuid":"00000000-0000-4000-9000-000000000001","repositories":"",
        "host_status":null,"last_seen_on":null,"last_inventory_on":relatif(json!(quand(releve))),
        "last_logged_on_user":if tous(13){Value::Null}else{json!(compte)},"audit_status":null,
        "wapt_version":if ancien{"2.6.0.17392"}else{"2.6.1.17765"},"host_packages_filter":null,
        "wuauserv_status":null,"waptwua_rules":null,"status_hashes":null,"last_update_status":null,
        "created_on":"2026-01-15T10:00:00","updated_on":quand(vu)
    });
    let empreinte = format!("{i:08x}");
    fiche["status_hashes"] = relatif(json!({"installed_softwares":empreinte,"waptwua_updates_localstatus":empreinte}));
    fiche["depends"] = json!(if tous(2) { "demo-socle" } else { "" });
    fiche["wapt_status"] = json!({
        "wapt-version-full":fiche["wapt_version"],"wapt-get-version":fiche["wapt_version"],
        "waptservice_protocol":"http","waptservice_port":8088,"updated_on":quand(vu),
        "remote_reboot_allowed":true,"remote_shutdown_allowed":false,"wol_relay":i%20==10
    });
    // Un agent ancien n’envoie pas ce champ. Une liste vide dit « aucun redémarrage ».
    if !ancien {
        fiche["wapt_status"]["pending_reboot_reasons"] = if tous(10) { json!(["Windows Update"]) } else { json!([]) };
    }
    fiche["host_capabilities"] = json!({"wapt_edition":"enterprise","architecture":"x64","wapt_version":fiche["wapt_version"]});
    fiche["waptwua_status"] = json!({"status":if tous(5){"PENDING_UPDATES"}else{"OK"},"last_scan_date":quand(vu-Duration::days(1)),"last_scan_duration":41,"last_error":""});
    fiche["host_info"] = relatif(json!({
        "computer_name":nom,"computer_fqdn":fqdn,"domain_name":DOMAINE,"netbios_domain":"WXDEMO",
        "cpu_name":"Processeur fictif 8 cœurs","windows_version_full":format!("{compilation}.4460"),
        "windows_version_ubr":4460,"os_name":edition,"os_release_name":if dix{"22H2"}else{"23H2"},
        "installation_date":"2026-01-15T09:00:00","bios_date":"2025-06-18","serial_nr":serie,
        "system_manufacturer":"Fabricant fictif","system_productname":modele,"networking":[],
        "profiles_users":[format!("demo.u{i:03}")],"local_administrators":["Administrateur","WXDEMO\\GG Support annuaire"],
        "local_groups":{"Administrateurs":["Administrateur","WXDEMO\\GG Support annuaire"],"Utilisateurs":[format!("WXDEMO\\demo.u{i:03}")]},
        "updated_on":quand(releve)
    }));
    fiche["host_metrics"] = relatif(json!({
        "physical_memory":if tous(9){8*GO}else{16*GO},"last_bootup_time":quand(vu-Duration::days(1+i as i64%30)),
        "local_drives":{"C":{"Size":disque,"FreeSpace":libre,"FileSystem":"NTFS","DriveType":3,"Label":"Système"}},
        "updated_on":quand(releve)
    }));
    fiche["host_networking"] = json!({"dns_servers":["192.0.2.53"],"main_ip":[ip],"interfaces":reseau});

    let version = |nom: &str, v: &str| {
        let p = depot.iter().find(|p| p["package"] == nom && p["version"] == v);
        p.unwrap_or_else(|| panic!("paquet absent du dépôt : {nom} {v}"))
    };
    let il_y_a = |jours: i64| vu - Duration::days(jours);
    let mut paquets = vec![
        pose(&uuid, version("demo-archiveur", if tous(4) { "24.0-2" } else { "24.10-1" }), "OK", il_y_a(60)),
        pose(&uuid, version("demo-lecteur", "5.2-4"), "OK", il_y_a(90)),
    ];
    let retard = tous(7) && !tous(17);
    paquets.push(pose(&uuid, version("demo-navigateur", if retard { "127.0-1" } else { "128.0-1" }), "OK", il_y_a(12)));
    if tous(5) {
        paquets.push(pose(&uuid, version("demo-polices", "1.0-1"), "OK", il_y_a(200)));
        paquets.push(pose(&uuid, version("demo-bureau", "7.6-2"), "OK", il_y_a(200)));
    }
    if tous(17) {
        paquets.push(pose(&uuid, version("demo-agenda", "3.4-1"), "ERROR", il_y_a(2)));
    }
    if tous(19) || i % 10 == 3 {
        paquets[1]["last_audit_status"] = json!(if tous(19) { "ERROR" } else { "WARNING" });
        paquets[1]["last_audit_output"] = json!(if tous(19) { "Audit: ERROR\nversion mismatch" } else { "Audit: WARNING" });
    }
    if retard {
        let suite = "demo-navigateur (=128.0-1)";
        fiche["last_update_status"] = json!({"upgrades":[suite],
            "pending":{"install":[],"additional":[],"upgrade":[suite],"remove":[]}});
    }
    let logiciel = |rang: usize, nom: &str, version: Value, editeur: Value, paquet: Value| {
        json!({"id":i*100+rang,"host":uuid,"software_id":rang,"name":nom,"version":version,"publisher":editeur,
            "key":format!("{{DEMO-{rang}}}"),"system_component":0,"uninstall_string":"","install_location":"",
            "install_date":"20260704","normalized_name":null,"package":paquet})
    };
    let mut logiciels = vec![
        logiciel(1, "Archiveur démo (x64)", json!(if tous(4) { "24.0" } else { "24.10" }), json!("Éditeur fictif"), json!("demo-archiveur")),
        logiciel(2, "Navigateur démo", json!(if retard { "127.0" } else { "128.0" }), json!("Éditeur fictif"), json!("demo-navigateur")),
        logiciel(3, "Lecteur démo 5", json!("5.2"), json!("Atelier fictif"), json!("demo-lecteur")),
    ];
    if tous(6) {
        // Posé à la main, sans version ni éditeur au registre.
        logiciels.push(logiciel(4, "Outil interne démo", Value::Null, Value::Null, Value::Null));
    }
    let correctif = |kb: &str, titre: &str, gravite: &str, pose: bool| {
        json!({"id":format!("{i}-{kb}"),"host":uuid,"update_id":format!("maj-{kb}"),"title":titre,"kbids":[kb],
            "severity":gravite,"product":"Windows","classification":"Security Updates",
            "local_status_installed":pose,"local_status_downloaded":pose,"local_status_hidden":false,
            "local_status_status":if pose{"OK"}else{"PENDING"},"status":if pose{"OK"}else{"PENDING"},
            "install_date":pose.then(||quand(il_y_a(20)))})
    };
    let correctifs = vec![
        correctif("5099001", "Mise à jour cumulative fictive (KB5099001)", "Critical", !tous(5)),
        correctif("5099002", "Mise à jour .NET fictive (KB5099002)", "Important", true),
    ];
    let systeme = json!({"Win32_ComputerSystem":{"Name":nom,"Manufacturer":"Fabricant fictif","Model":modele,
        "TotalPhysicalMemory":16*GO,"PartOfDomain":true,"UserName":if connecte{json!(compte)}else{Value::Null}},
        "Win32_BIOS":{"Manufacturer":"Fabricant fictif","SMBIOSBIOSVersion":"1.4.2","SerialNumber":serie,"ReleaseDate":"20250618000000.000000+000"}});
    let audits = if jamais {
        vec![]
    } else {
        vec![json!({"id":i,"host_id":uuid,"value_id":i,"value_date":quand(releve),"value_section":"host_inventory","value_key":"wmi","value":systeme})]
    };
    let mut poste = Poste {
        fiche,
        connecte,
        paquets,
        logiciels,
        correctifs,
        audits,
        file: File::default(),
        echecs: vec![],
    };
    poste.publier(vu);
    if ancien {
        poste.fiche["last_seen_on"] = json!(sans_zone(vu));
    }
    poste
}
