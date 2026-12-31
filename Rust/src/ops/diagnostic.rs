//! Diagnostics en lecture seule. Pas de messages d’événement, de noms de
//! documents imprimés, de contenu de fichier ou de paramètres WQL de la page.
use super::*;

const KINDS: &[&str] = &[
    "Disques",
    "Batterie",
    "Impression",
    "Correctifs",
    "Pilotes",
    "WindowsUpdate",
    "Memoire",
    "Materiel",
    "Horloge",
    "Profils",
    "Reseau",
    "Fiabilite",
];
pub(super) fn known(kind: &str) -> bool {
    KINDS.contains(&kind)
}

fn fix_date(s: &str) -> Option<Date> {
    let s = s.trim();
    if s.len() == 16 && s.bytes().all(|n| n.is_ascii_hexdigit()) {
        let seconds = (u64::from_str_radix(s, 16).ok()? / 10_000_000) as i64 - 11644473600;
        return OffsetDateTime::from_unix_timestamp(seconds)
            .ok()
            .map(|t| t.date());
    }
    let ymd = |year: &str, month: &str, day: &str| {
        Date::from_calendar_date(
            year.parse().ok()?,
            month.parse::<u8>().ok()?.try_into().ok()?,
            day.parse().ok()?,
        )
        .ok()
    };
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        return ymd(&s[..4], &s[4..6], &s[6..]);
    }
    let mut parts = s.split(['-', '/']);
    let (a, b, c) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    if a.len() == 4 {
        ymd(a, b, c)
    } else if c.len() == 4 {
        ymd(c, b, a).or_else(|| ymd(c, a, b))
    } else {
        None
    }
}

pub(super) type Source = (&'static str, u64, &'static str);
pub(super) const UPDATE: &[Source] = &[
    (
        "Microsoft-Windows-WindowsUpdateClient",
        19,
        "Installation réussie",
    ),
    (
        "Microsoft-Windows-WindowsUpdateClient",
        20,
        "Échec installation",
    ),
];
pub(super) const SYSTEM: &[Source] = &[
    (
        "Microsoft-Windows-Kernel-Power",
        41,
        "Redémarrage après interruption",
    ),
    ("EventLog", 6008, "Arrêt inattendu"),
    (
        "Microsoft-Windows-WER-SystemErrorReporting",
        1001,
        "Redémarrage après erreur système",
    ),
    ("User32", 1074, "Arrêt ou redémarrage demandé"),
];
pub(super) const APP: &[Source] = &[
    ("Application Error", 1000, "Plantage applicatif"),
    ("Application Hang", 1002, "Application bloquée"),
];

/// Événements d’un journal depuis `start`, limités aux sources écrites ici.
pub(super) fn journal(log: &str, fields: &str, start: OffsetDateTime, sources: &[Source]) -> String {
    let filter: Vec<_> = sources
        .iter()
        .map(|(src, code, _)| format!("(SourceName='{src}' AND EventCode={code})"))
        .collect();
    format!(
        "SELECT TimeGenerated,EventCode,SourceName{fields} FROM Win32_NTLogEvent WHERE Logfile='{log}' AND TimeGenerated >= '{:04}{:02}{:02}{:02}{:02}{:02}.000000+000' AND ({})",
        start.year(), start.month() as u8, start.day(), start.hour(), start.minute(), start.second(), filter.join(" OR ")
    )
}
/// Une ligne reconnue par sa source et son numéro. Le même numéro sert à plusieurs programmes.
pub(super) fn known_event(r: &Row, sources: &[Source]) -> Option<(OffsetDateTime, Source)> {
    let source = sources.iter().find(|(source, id, _)| r.is("SourceName", source) && r.num("EventCode") == Some(*id))?;
    Some((r.time("TimeGenerated")?, *source))
}
fn events(c: &dyn Cim, updates: bool, out: &mut Vec<String>) {
    let now = OffsetDateTime::now_utc();
    let start = now - time::Duration::days(7);
    let logs: &[(&str, &[Source])] = if updates {
        &[("System", UPDATE)]
    } else {
        &[("System", SYSTEM), ("Application", APP)]
    };
    let mut entries = Vec::new();
    let mut missing = false;
    out.push("Événements ciblés sur 7 jours  ·  20 plus récents parmi les résultats".into());
    for &(log, sources) in logs {
        let Ok(rows) = c.query(&journal(log, "", start, sources), 201) else {
            missing = true;
            out.push(format!(
                "Lecture impossible ou incomplète du journal {log}."
            ));
            continue;
        };
        if rows.len() > 200 {
            out.push(format!(
                "Journal {log} limité à 200 événements. Des entrées peuvent manquer."
            ))
        }
        for item in rows.iter().take(200) {
            if let Some((t, (_, code, label))) = known_event(item, sources).filter(|(t, _)| *t >= start && *t <= now) {
                entries.push((t, code, label))
            }
        }
    }
    if entries.is_empty() && !missing {
        out.push("Aucun événement correspondant sur cette période.".into())
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (t, code, label) in entries.into_iter().take(20) {
        out.push(format!("{}  ·  {label}  ·  ID {code}", stamp(t)))
    }
}

/// Moins de 10 Gio ou de 10 % libres. Le même seuil sert au bilan, au diagnostic et au contrôle rapide.
pub(super) fn scarce(free: f64, pct: f64) -> bool {
    free < 10. || pct < 10.
}
/// Heure UTC du poste, écart estimé et durée de la lecture, en secondes.
pub(super) fn clock(c: &dyn Cim) -> Res<(OffsetDateTime, f64, f64)> {
    let before = OffsetDateTime::now_utc();
    let clock = c.one("SELECT Year,Month,Day,Hour,Minute,Second FROM Win32_UTCTime")?;
    let elapsed = (OffsetDateTime::now_utc() - before).as_seconds_f64();
    let make = || {
        let n = |field| clock.raw(field).parse::<u8>().ok();
        Date::from_calendar_date(
            clock.raw("Year").parse().ok()?,
            n("Month")?.try_into().ok()?,
            n("Day")?,
        )
        .ok()?
        .with_hms(n("Hour")?, n("Minute")?, n("Second")?)
        .ok()
    };
    let t = make().ok_or("Date du poste indisponible.")?.assume_utc();
    Ok((t, (t - before).as_seconds_f64() - elapsed / 2., elapsed))
}

pub(super) fn run(c: &dyn Cim, os: &Row, pc: &Row, kind: &str) -> Res<Value> {
    let mut out = Vec::<String>::new();
    let mut graphics = Value::Null;
    match kind {
        "Disques" => {
            let mut rows=c.query("SELECT DeviceID,DriveType,Size,FreeSpace,FileSystem FROM Win32_LogicalDisk WHERE DriveType=3 OR DriveType=2",26)?;
            if rows.is_empty() {
                out.push("Aucun volume fixe signalé.".into())
            }
            rows.sort_by_cached_key(|r| (r.is("DriveType", "2"), r.text("DeviceID")));
            for r in rows {
                // Une clé USB presque pleine n’est pas une panne du poste.
                let removable = r.is("DriveType", "2");
                let id = format!("{}{}", r.text("DeviceID"), if removable { "  ·  Amovible" } else { "" });
                if let Some((free, size, pct)) = r.disk() {
                    let alert = if !removable && scarce(free, pct) {
                        "  ·  Espace faible"
                    } else {
                        ""
                    };
                    out.push(format!("{id}  ·  {}  ·  {free:.1} Gio libres sur {size:.1} Gio ({pct:.1} %){alert}",r.text("FileSystem")));
                } else if removable {
                    out.push(format!("{id}  ·  Lecteur vide ou protégé"))
                } else {
                    out.push(format!("{id}  ·  Espace indisponible"))
                }
            }
            out.push(
                "Alerte sous 10 % ou 10 Gio libres. Les lecteurs réseau ne sont pas inclus.".into(),
            );
        }
        "Batterie" => {
            let rows=c.query("SELECT BatteryStatus,EstimatedChargeRemaining,DesignCapacity,FullChargeCapacity FROM Win32_Battery",8)?;
            let states = [
                "Inconnu",
                "En décharge",
                "Sur secteur",
                "Chargée",
                "Charge faible",
                "Charge critique",
                "En charge",
                "En charge, niveau haut",
                "En charge, niveau bas",
                "En charge, niveau critique",
                "Inconnu",
                "Charge partielle",
            ];
            if rows.is_empty() {
                out.push("Aucune batterie signalée par Windows.".into())
            }
            for (index, r) in rows.iter().enumerate() {
                let state = states
                    .get(r.num("BatteryStatus").unwrap_or(0) as usize)
                    .unwrap_or(&"Inconnu");
                let charge = r
                    .num("EstimatedChargeRemaining")
                    .filter(|&n| n <= 100)
                    .map(|p| format!("{p} %{}", if p <= 20 { "  ·  Niveau faible" } else { "" }))
                    .unwrap_or_else(|| "Niveau inconnu".into());
                out.push(format!("Batterie {}  ·  {state}  ·  {charge}", index + 1));
                match (r.num("FullChargeCapacity"), r.num("DesignCapacity")) {
                    (Some(full), Some(design)) if full > 0 && design > 0 => out.push(format!(
                        "Capacité à pleine charge  ·  {:.0} % de la capacité initiale",
                        100. * full as f64 / design as f64
                    )),
                    _ => out.push(
                        "Usure non évaluée. La batterie ne fournit pas les deux capacités.".into(),
                    ),
                }
            }
        }
        "Impression" => {
            let spool = c.query("SELECT State FROM Win32_Service WHERE Name='Spooler'", 1)?;
            if !spool.first().is_some_and(|s| s.is("State", "Running")) {
                out.push("Spouleur arrêté ou absent. Files indisponibles.".into())
            } else {
                out.push("Spouleur actif.".into());
                let mut printers = c.query(
                    "SELECT Name,PrinterStatus,WorkOffline FROM Win32_Printer",
                    usize::MAX,
                )?;
                if printers.is_empty() {
                    out.push("Aucune imprimante visible dans ce contexte.".into())
                }
                printers.sort_by_cached_key(|r| r.text("Name"));
                for r in printers.iter().take(30) {
                    let label = match r.num("PrinterStatus") {
                        _ if r.yes("WorkOffline") => "Hors connexion",
                        Some(7) => "Hors connexion",
                        Some(3) => "Au repos",
                        Some(4) => "Impression",
                        Some(5) => "Préchauffage",
                        _ => "État non confirmé",
                    };
                    out.push(format!("{}  ·  {label}", r.text("Name")))
                }
                if printers.len() > 30 {
                    out.push("Affichage limité aux 30 premières imprimantes.".into())
                }
                let n = c.query("SELECT JobId FROM Win32_PrintJob", 101)?.len();
                out.push(if n > 100 {
                    "Plus de 100 travaux en file.".into()
                } else {
                    format!("Travaux en file  ·  {n}")
                });
                out.push(
                    "Les imprimantes propres à une session utilisateur peuvent être absentes."
                        .into(),
                );
            }
        }
        "Correctifs" => {
            let mut rows = Vec::new();
            for r in c.query(
                "SELECT HotFixID,InstalledOn FROM Win32_QuickFixEngineering",
                usize::MAX,
            )? {
                let id = r.raw("HotFixID").to_ascii_uppercase();
                if id.strip_prefix("KB").is_some_and(|s| {
                    !s.is_empty() && s.len() < 20 && s.bytes().all(|b| b.is_ascii_digit())
                }) {
                    rows.push((fix_date(r.raw("InstalledOn")), id))
                }
            }
            out.push(format!(
                "{} référence(s) KB rapportée(s) par Windows  ·  30 plus récentes au maximum",
                rows.len()
            ));
            rows.sort_by_key(|r| std::cmp::Reverse(r.0));
            for (dt, id) in rows.into_iter().take(30) {
                out.push(format!(
                    "{}  ·  {id}",
                    dt.map(date).unwrap_or_else(|| "Date inconnue".into())
                ))
            }
            out.push("Historique CBS partiel. Dates ambiguës lues en jour/mois/année. Cette liste ne détermine pas les mises à jour manquantes.".into());
        }
        "Pilotes" => {
            let mut rows=c.query("SELECT Name,ConfigManagerErrorCode FROM Win32_PnPEntity WHERE ConfigManagerErrorCode <> 0",usize::MAX)?;
            rows.sort_by_cached_key(|r| r.text("Name"));
            if rows.is_empty() {
                out.push("Aucune anomalie PnP signalée.".into())
            }
            for r in rows.iter().take(40) {
                let label = match r.num("ConfigManagerErrorCode") {
                    Some(10) => "Démarrage impossible",
                    Some(22) => "Périphérique désactivé",
                    Some(28) => "Pilote non installé",
                    Some(43) => "Périphérique arrêté par Windows",
                    _ => "À vérifier dans le Gestionnaire de périphériques",
                };
                out.push(format!(
                    "{}  ·  Code {}  ·  {label}",
                    r.text("Name"),
                    r.text("ConfigManagerErrorCode")
                ))
            }
            out.push(
                "40 anomalies au maximum. Aucun contrôle des versions disponibles en ligne.".into(),
            );
        }
        "WindowsUpdate" => {
            let services=c.query("SELECT Name,State,StartMode FROM Win32_Service WHERE Name='wuauserv' OR Name='BITS' OR Name='UsoSvc'",3)?;
            for name in ["wuauserv", "BITS", "UsoSvc"] {
                let Some(s) = services.iter().find(|s| s.is("Name", name)) else {
                    out.push(format!("{name}  ·  Service introuvable"));
                    continue;
                };
                let mode = match s.raw("StartMode") {
                    "Auto" => "Automatique",
                    "Manual" => "Manuel",
                    "Disabled" => "Désactivé, vérifier la stratégie",
                    _ => "Mode inconnu",
                };
                let state = match s.raw("State") {
                    "Running" => "En cours",
                    "Stopped" => "Arrêté",
                    _ => "Transition ou pause",
                };
                out.push(format!("{name}  ·  {state}  ·  {mode}"))
            }
            out.push("Un service à démarrage manuel peut être arrêté au repos. Aucune recherche de mise à jour lancée.".into());
            events(c, true, &mut out)
        }
        "Memoire" => {
            match (
                os.num("TotalVisibleMemorySize"),
                os.num("FreePhysicalMemory"),
            ) {
                (Some(total), Some(free)) if total > 0 && free <= total => {
                    let pct = 100. * free as f64 / total as f64;
                    out.push(format!(
                        "Mémoire disponible  ·  {:.2} Gio sur {:.2} Gio ({pct:.1} %)",
                        free as f64 / 1048576.,
                        total as f64 / 1048576.
                    ));
                    if pct < 10. {
                        out.push("Moins de 10 % disponibles au moment de la mesure. À confirmer sous charge.".into())
                    }
                }
                _ => out.push("Mémoire disponible non renseignée.".into()),
            }
            let ram = c.query(
                "SELECT DeviceLocator,Capacity,ConfiguredClockSpeed FROM Win32_PhysicalMemory",
                32,
            )?;
            if ram.is_empty() {
                out.push("Aucune barrette détaillée par le micrologiciel.".into())
            }
            for r in ram {
                let speed = r
                    .num("ConfiguredClockSpeed")
                    .filter(|&n| n > 0)
                    .map(|n| format!("{n} MHz"))
                    .unwrap_or_else(|| "Fréquence inconnue".into());
                let size = r
                    .num("Capacity")
                    .map(|n| format!("{:.1} Gio", n as f64 / GIB))
                    .unwrap_or_else(|| DASH.into());
                out.push(format!(
                    "{}  ·  {size}  ·  {speed}",
                    r.text("DeviceLocator")
                ))
            }
        }
        "Materiel" => {
            let bios = c.one("SELECT SMBIOSBIOSVersion,ReleaseDate FROM Win32_BIOS")?;
            out.push(format!(
                "Modèle  ·  {}  ·  {}",
                pc.text("Manufacturer"),
                pc.text("Model")
            ));
            out.push(format!(
                "BIOS  ·  {}  ·  {}",
                bios.text("SMBIOSBIOSVersion"),
                bios.time("ReleaseDate")
                    .map(|t| date(t.date()))
                    .unwrap_or_else(|| "Date inconnue".into())
            ));
            let cpu = c.query("SELECT Name,NumberOfCores FROM Win32_Processor", 8)?;
            let gpu = c.query("SELECT Name,DriverVersion FROM Win32_VideoController", 8)?;
            for r in &cpu {
                out.push(format!(
                    "CPU  ·  {}  ·  {} cœurs",
                    r.text("Name"),
                    r.text("NumberOfCores")
                ))
            }
            for r in &gpu {
                out.push(format!(
                    "Vidéo  ·  {}  ·  Pilote {}",
                    r.text("Name"),
                    r.text("DriverVersion")
                ))
            }
            // Pour comparer les postes d’un même modèle. Une version absente reste absente.
            let read = |r: &Row, key| Some(safe(r.raw(key))).filter(|s| !s.is_empty());
            graphics = json!({"maker":read(pc, "Manufacturer"),"model":read(pc, "Model"),
                "cards":gpu.iter().map(|r| json!({"name":read(r, "Name"),"version":read(r, "DriverVersion")})).collect::<Vec<_>>()});
            if cpu.is_empty() || gpu.is_empty() {
                out.push(
                    "Inventaire incomplet. Certains composants ne sont pas exposés par Windows."
                        .into(),
                )
            }
        }
        "Horloge" => {
            let (t, offset, elapsed) = clock(c)?;
            out.push(format!(
                "Heure du poste  ·  {} {:02}:{:02}:{:02} UTC",
                date(t.date()),
                t.hour(),
                t.minute(),
                t.second()
            ));
            out.push(format!(
                "Écart estimé avec le poste technicien  ·  {offset:+.1} s"
            ));
            if offset.abs() > 60. {
                out.push(
                    "Écart supérieur à une minute. Vérifiez la synchronisation des deux postes."
                        .into(),
                )
            }
            if elapsed > 2. {
                out.push("Temps de réponse élevé. Précision réduite.".into())
            }
            let svc = c.query("SELECT State FROM Win32_Service WHERE Name='W32Time'", 1)?;
            out.push(
                if svc.first().is_some_and(|s| s.is("State", "Running")) {
                    "Service de temps Windows en cours."
                } else {
                    "Service de temps Windows arrêté ou absent."
                }
                .into(),
            );
            out.push("Mesure indicative. Aucune requête NTP effectuée.".into());
        }
        "Profils" => {
            let profiles = c.query(
                "SELECT Loaded,Status,LastUseTime FROM Win32_UserProfile WHERE Special=FALSE",
                usize::MAX,
            )?;
            let limit = OffsetDateTime::now_utc() - time::Duration::days(90);
            let live = profiles.iter().filter(|r| r.yes("Loaded")).count();
            let tmp = profiles
                .iter()
                .filter(|r| r.num("Status").unwrap_or(0) & 1 != 0)
                .count();
            let bad = profiles
                .iter()
                .filter(|r| r.num("Status").unwrap_or(0) & 8 != 0)
                .count();
            let old = profiles
                .iter()
                .filter(|r| !r.yes("Loaded") && r.time("LastUseTime").is_some_and(|t| t < limit))
                .count();
            out.push(format!(
                "Profils hors système  ·  {}  ·  {live} chargé(s)",
                profiles.len()
            ));
            out.push(format!("Temporaires  ·  {tmp}"));
            out.push(format!("Signalés comme endommagés  ·  {bad}"));
            out.push(format!(
                "Dernière utilisation connue antérieure à 90 jours, profil non chargé  ·  {old}"
            ));
            if tmp + bad > 0 {
                out.push("Vérifiez le service de profils et les erreurs de connexion.".into())
            }
            out.push(
                "Comptage uniquement. Les dates remontées par Windows peuvent être incomplètes."
                    .into(),
            )
        }
        "Reseau" => {
            let cards=c.query("SELECT Description,IPAddress,DNSServerSearchOrder,DefaultIPGateway,DHCPEnabled FROM Win32_NetworkAdapterConfiguration WHERE IPEnabled=TRUE",16)?;
            if cards.is_empty() {
                out.push("Aucune carte IP active signalée.".into())
            }
            for r in cards {
                out.push(format!(
                    "{}  ·  {}",
                    r.text("Description"),
                    if r.yes("DHCPEnabled") {
                        "DHCP"
                    } else {
                        "Sans DHCP"
                    }
                ));
                for (field, title) in [
                    ("IPAddress", "IP"),
                    ("DefaultIPGateway", "Passerelle"),
                    ("DNSServerSearchOrder", "DNS"),
                ] {
                    out.push(format!("{title}   {}", r.text(field)))
                }
                if r.raw("DNSServerSearchOrder").is_empty() {
                    out.push("Aucun serveur DNS remonté pour cette carte.".into())
                }
                if r.raw("IPAddress")
                    .split(',')
                    .any(|a| a.trim_start().starts_with("169.254."))
                {
                    out.push("Adresse locale automatique. Vérifiez la liaison et le DHCP.".into())
                }
            }
            out.push(
                "Configuration déclarée de 16 cartes au maximum. Aucun test de connectivité."
                    .into(),
            )
        }
        "Fiabilite" => {
            events(c, false, &mut out);
            out.push("Plusieurs événements peuvent correspondre au même incident. Les causes restent à confirmer.".into())
        }
        _ => return Err("Type de diagnostic inconnu.".into()),
    }
    let mut result = json!({"text":out.join("\r\n")});
    if !graphics.is_null() {
        result["graphics"] = graphics;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake;
    impl Cim for Fake {
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture uniquement")
        }
        fn query(&self, q: &str, _: usize) -> Res<Vec<Row>> {
            assert!(
                q.starts_with("SELECT ")
                    && !q.contains('*')
                    && !q.contains("Message")
                    && !q.contains("Document")
            );
            Ok(vec![row(&[
                ("State", "Running"),
                ("Name", "Test"),
                ("Size", "10000000000"),
                ("FreeSpace", "512"),
                ("DeviceID", "C:"),
                ("Year", "2025"),
                ("Month", "1"),
                ("Day", "1"),
                ("Hour", "12"),
                ("Minute", "1"),
                ("Second", "33"),
                ("HotFixID", "KB12345"),
                ("InstalledOn", "1/2/2024"),
                ("IPAddress", "169.254.1.1"),
            ])])
        }
    }
    #[test]
    fn all_read_only() {
        for kind in KINDS {
            let result = run(&Fake, &Row::default(), &Row::default(), kind).unwrap();
            let text = result["text"].as_str().unwrap();
            assert!(!text.is_empty());
            if *kind == "Disques" {
                assert!(text.contains("Espace faible"))
            }
            if *kind == "Correctifs" {
                assert!(text.contains("01/02/2024"))
            }
            if *kind == "Reseau" {
                assert!(text.contains("automatique"))
            }
            // Une version de pilote non fournie reste absente, jamais une valeur inventée.
            let cards = json!({"maker":null,"model":null,"cards":[{"name":"Test","version":null}]});
            assert_eq!(result.get("graphics"), (*kind == "Materiel").then_some(&cards));
        }
    }
    /// Une clé USB suit les volumes fixes, sans fausse alerte. Un lecteur vide reste signalé.
    #[test]
    fn volumes_amovibles() {
        struct Volumes;
        impl Cim for Volumes {
            fn invoke(&self, _: Method<'_>) -> Res<u32> {
                panic!("lecture uniquement")
            }
            fn query(&self, q: &str, _: usize) -> Res<Vec<Row>> {
                assert!(!q.contains("LogicalDisk") || q.contains("DriveType=2"));
                let full = [("Size", "10000000000"), ("FreeSpace", "512")];
                let volume = |id, kind, space: &[(&'static str, &'static str)]| row(&[&[("DeviceID", id), ("DriveType", kind)], space].concat());
                Ok(if q.contains("LogicalDisk") { vec![volume("E:", "2", &full), volume("F:", "2", &[]), volume("C:", "3", &full)] } else { vec![] })
            }
        }
        let v = run(&Volumes, &Row::default(), &Row::default(), "Disques").unwrap();
        let lines = v["text"].as_str().unwrap().lines().filter(|l| l.contains(":  ·")).collect::<Vec<_>>();
        assert!(lines[0].starts_with("C:") && lines[0].ends_with("Espace faible"), "{lines:?}");
        assert!(lines[1].starts_with("E:  ·  Amovible") && !lines[1].contains("Espace faible"), "{lines:?}");
        assert_eq!(lines[2], "F:  ·  Amovible  ·  Lecteur vide ou protégé");
    }
    #[test]
    fn hotfix_dates() {
        assert_eq!(fix_date("20240503"), fix_date("3/5/2024"));
        assert_eq!(fix_date("2024-12-30"), fix_date("12/30/2024"));
        assert_eq!(fix_date("019DB1DED53E8000"), fix_date("1970-01-01"));
        assert!(fix_date("31/02/2024").is_none())
    }
}
